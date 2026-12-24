import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, type PersonClient } from "../../src/index.ts"
import { startModelProvider } from "../fake-model-probe.ts"
import { refusalCode } from "../group-turns.ts"
import { startPostgresDeployment } from "../postgres-deployment.ts"

export default story(
  {
    rule: "DSEC-007",
    scenario: "secrets-failover-and-kms-outage",
    needs: ["world.postgres"],
  },
  async ({ seed, abort }) => {
    const provider = await startModelProvider()
    try {
      const cell = await startPostgresDeployment({
        abort,
        extraEnv: {
          NESSA_EGRESS_ANTHROPIC_URL: provider.anthropicUrl,
          NESSA_EGRESS_OPENAI_URL: provider.openaiUrl,
          NESSA_EGRESS_REPORT_ACCOUNTS: provider.reportAccountsPath,
        },
      })
      try {
        const provisioned = await cell.provision(abort)
        assert.equal(provisioned.status, 0, `provisioning failed: ${provisioned.text}`)

        const replicaA = await cell.start("a", abort)
        const replicaB = await cell.start("b", abort)
        const first = await cell.leader([replicaA, replicaB], abort, 60_000)
        const standby = first === replicaA ? replicaB : replicaA
        assert.equal(standby.running(), true, "standby replica is running beside leader")

        const tag = `eval-secrets-${seed}-${randomUUID()}`
        let admin: PersonClient | undefined = await cell.connect(first)
        let successor: PersonClient | undefined
        let teamId: string | undefined
        try {
          const listed = await admin.calls.organization.listGroups()
          const root = listed.groups.find((group) => group.parentId === null)
          assert.ok(root, "root group exists")
          teamId = (
            await admin.calls.organization.createGroup({
              revision: listed.revision,
              parentId: root.id,
              name: `${tag} team`,
            })
          ).groupId
          const empty = await admin.calls.account.listModelKeys({ groupId: teamId })
          const key = provider.key(`${tag}-team`)

          await cell.kms.down(abort)
          const outage = await refusalCode(
            admin.calls.account.setModelKey(
              {
                revision: empty.revision,
                groupId: teamId,
                provider: "anthropic",
                apiKey: key,
              },
              { requestId: `${tag}-outage` },
            ),
          )
          assert.equal(outage, "model_account_store_unavailable")
          const untouched = await admin.calls.account.listModelKeys({ groupId: teamId })
          assert.equal(untouched.revision, empty.revision)
          assert.equal(untouched.keys.length, 0)
          await cell.kms.up(abort)

          const callsBeforeSet = await cell.kms.calls(abort)
          const set = await admin.calls.account.setModelKey(
            {
              revision: untouched.revision,
              groupId: teamId,
              provider: "anthropic",
              apiKey: key,
            },
            { requestId: `${tag}-set` },
          )
          assert.equal(set.applied, true)
          assert.ok((await cell.kms.calls(abort)) > callsBeforeSet)

          for (const [what, changed] of [
            ["no key service", { NESSA_KMS_KEY_ID: undefined }],
            [
              "a key the key service does not know",
              { NESSA_KMS_KEY_ID: "alias/mistyped" },
            ],
          ] as const) {
            const unfit = await cell.start("unfit", abort, changed)
            const stopped = await unfit.exited(15_000, abort)
            if (!stopped) await unfit.stop()
            assert.equal(stopped, true, `unfit replica (${what}) refused to start`)
            assert.ok(
              unfit.log().includes("key service"),
              `unfit replica (${what}) explained key service refusal`,
            )
          }

          const epoch = first.epoch()
          admin.close()
          admin = undefined
          first.kill()
          assert.equal(await first.exited(5_000, abort), true)

          const next = await cell.leader([standby], abort, 30_000 + cell.ttlMs * 4)
          assert.ok(next.epoch() > epoch, `new leader epoch ${next.epoch()} > ${epoch}`)

          successor = await cell.connect(next)
          const held = await successor.calls.account.listModelKeys({ groupId: teamId })
          assert.deepEqual(held.keys, ["anthropic"])

          const callsBeforeClear = await cell.kms.calls(abort)
          const cleared = await successor.calls.account.deleteModelKey(
            { revision: held.revision, groupId: teamId, provider: "anthropic" },
            { requestId: `${tag}-clear` },
          )
          assert.equal(cleared.applied, true)
          assert.ok((await cell.kms.calls(abort)) > callsBeforeClear)

          const after = await successor.calls.account.listModelKeys({ groupId: teamId })
          assert.equal(after.keys.length, 0)
        } finally {
          await cell.kms.up(AbortSignal.timeout(10_000)).catch(() => {})
          const client = successor ?? admin
          if (client) {
            if (teamId) {
              const { revision } = await client.calls.organization
                .listGroups()
                .catch(() => ({ revision: 0 }))
              if (revision > 0) {
                await client.calls.organization
                  .deleteGroup({ revision, groupId: teamId })
                  .catch(() => {})
              }
            }
            client.close()
          }
        }
      } finally {
        await cell.close()
      }
    } finally {
      await provider.close()
    }
  },
)
