import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { startPostgresDeployment } from "../postgres-deployment.ts"

const OTHER_VERSION = 99

const schemaOf = (prefix: string, deployment: string) =>
  `${prefix}_${deployment.replaceAll("-", "_")}`

export default story(
  {
    rule: "DADM-002",
    scenario: "schema-refusal-check-and-recreate",
    needs: ["world.postgres"],
  },
  async ({ abort }) => {
    const cell = await startPostgresDeployment({ abort })
    try {
      const provisioned = await cell.provision(abort)
      assert.equal(provisioned.status, 0, `provisioning failed: ${provisioned.text}`)

      const first = await cell.start("a", abort)
      await cell.leader([first], abort, 60_000)
      const started = first.epoch()
      assert.ok(started > 0, "first leader recorded positive epoch")

      const live = await cell.administer(
        ["recreate", "--confirm", cell.deployment],
        abort,
      )
      assert.notEqual(live.status, 0, "recreate refused while gateway leads")
      assert.match(live.text, /still holds/)

      await first.stop()

      const clean = await cell.administer(["check"], abort)
      assert.equal(clean.status, 0, `check failed on matching schema: ${clean.text}`)

      await cell.sql(
        cell.postgres,
        `UPDATE "${schemaOf("d", cell.deployment)}".nessa_schema_versions SET version=${OTHER_VERSION} WHERE component='deployment_lease'`,
        abort,
      )

      const refusedStart = await cell.start("b", abort)
      const ended = await refusedStart.exited(60_000, abort)
      assert.equal(ended, true, "gateway exited on mismatched schema version")
      assert.notEqual(refusedStart.exitCode(), 0, "gateway exited non-zero")
      assert.equal(refusedStart.leads(), false, "gateway did not lead")
      assert.ok(
        refusedStart.log().includes(`version ${OTHER_VERSION}`),
        `refusal log names version ${OTHER_VERSION}`,
      )
      await refusedStart.stop()

      const check = await cell.administer(["check"], abort)
      assert.notEqual(check.status, 0, "check fails on mismatched schema version")
      assert.ok(
        check.text.includes(
          `deployment_lease: version ${OTHER_VERSION}, this build needs`,
        ),
        `check reports version ${OTHER_VERSION}: ${check.text}`,
      )

      const stranger = await cell.administer(
        ["recreate", "--confirm", `${cell.deployment}-other`],
        abort,
      )
      assert.notEqual(stranger.status, 0, "recreate refuses another deployment id")
      assert.match(stranger.text, /another deployment/)
      assert.notEqual(
        (await cell.administer(["check"], abort)).status,
        0,
        "refused recreate left schema unchanged",
      )

      await waitFor(
        async () => {
          const held = await cell.sql(
            cell.postgres,
            `SELECT deadline >= clock_timestamp() FROM "${schemaOf("d", cell.deployment)}".deployment_lease`,
            abort,
          )
          return held !== "t"
        },
        (expired) => expired,
        AbortSignal.any([abort, AbortSignal.timeout(cell.ttlMs * 4 + 10_000)]),
        "deployment lease to expire after stop",
      )

      const recreated = await cell.administer(
        ["recreate", "--confirm", cell.deployment],
        abort,
      )
      assert.equal(recreated.status, 0, `recreate failed: ${recreated.text}`)
      const after = await cell.administer(["check"], abort)
      assert.equal(after.status, 0, `check failed after recreate: ${after.text}`)

      const auditedRaw = await cell.sql(
        cell.postgres,
        `SELECT fields->>'epoch' || ' ' || initiator FROM "${schemaOf("a", cell.deployment)}".audit_events WHERE kind='deployment.recreated' ORDER BY sequence`,
        abort,
      )
      const audited = auditedRaw
        .split("\n")
        .filter(Boolean)
        .map((line) => {
          const [epoch, initiator] = line.split(" ")
          return { epoch: Number(epoch), initiator }
        })
      assert.equal(audited.length, 1, "one deployment.recreated audit row recorded")
      assert.ok(audited[0]!.epoch > started, "recreate epoch is above prior leader epoch")
      assert.match(audited[0]!.initiator ?? "", /^operator:.+/)

      cell.emptyDataFolder()
      const fresh = await cell.provision(abort)
      assert.equal(
        fresh.status,
        0,
        `provisioning recreated deployment failed: ${fresh.text}`,
      )

      const again = await cell.start("c", abort)
      await cell.leader([again], abort, 60_000)
      assert.ok(
        again.epoch() > started,
        `recreated deployment leads at epoch ${again.epoch()} > ${started}`,
      )
    } finally {
      await cell.close()
    }
  },
)
