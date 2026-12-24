import assert from "node:assert/strict"
import {
  nessaClient,
  story,
  waitFor,
  waitForDirectorySync,
  type PersonClient,
} from "../../src/index.ts"
import { startHostedOidc } from "../../src/hosted-oidc.ts"
import { realTimer } from "../../src/time.ts"
import { refusalCode } from "../group-turns.ts"
import { signInHostedSession, type HostedSession } from "../hosted-window.ts"
import { startPostgresDeployment } from "../postgres-deployment.ts"

export default story(
  {
    rule: "HOSTED-001",
    scenario: "hosted-sign-in-survives-leader-failover",
    needs: ["world.postgres"],
  },
  async ({ world, seed, abort }) => {
    const timer = realTimer()
    const idp = await startHostedOidc({ provider: "workos", timer })
    try {
      const cell = await startPostgresDeployment({
        abort,
        extraEnv: idp.environment(),
      })
      try {
        const provisioned = await cell.provision(abort)
        assert.equal(provisioned.status, 0, `provisioning failed: ${provisioned.text}`)

        const replicaA = await cell.start("a", abort)
        const replicaB = await cell.start("b", abort)
        const first = await cell.leader([replicaA, replicaB], abort, 60_000)
        const standby = first === replicaA ? replicaB : replicaA

        const [stays, leaves, joins] = ["stays", "leaves", "joins"].map(
          (each) => `user_failover_${each}_${seed}`,
        ) as [string, string, string]
        const wallNow = () => world.clock.wallNow()

        idp.member(stays)
        idp.member(leaves)
        await waitForDirectorySync(idp, timer)

        const stayedFirst = await signInHostedSession(
          first.url,
          stays,
          wallNow,
          `eval-failover-${seed}`,
        )
        const goneFirst = await signInHostedSession(
          first.url,
          leaves,
          wallNow,
          `eval-failover-${seed}`,
        )
        const principal = stayedFirst.client.productSession?.principalId
        assert.ok(principal, "signed-in person has a principalId")

        const staysTokens = await stayedFirst.signIn.tokens()
        const goneTokens = await goneFirst.signIn.tokens()
        assert.ok(staysTokens, "stayed user holds tokens")
        assert.ok(goneTokens, "removed user held tokens")

        stayedFirst.client.close()
        goneFirst.client.close()

        first.kill()
        assert.equal(await first.exited(5_000, abort), true)

        idp.remove(leaves)
        idp.member(joins)

        const next = await cell.leader([standby], abort, 30_000 + cell.ttlMs * 4)
        await waitForDirectorySync(idp, timer)

        const { HostedSignIn, NessaClient } = await nessaClient()
        let resumedClient: PersonClient | undefined
        let added: HostedSession | undefined
        try {
          const nextSignIn = await HostedSignIn.forGateway(next.url, { now: wallNow })
          assert.ok(nextSignIn, "new leader advertises hosted sign-in")
          await nextSignIn.hold(staysTokens)
          const nextInstance = `eval-failover-next-${seed}`
          resumedClient = await waitFor(
            async () =>
              NessaClient.connect({
                stage: "ci",
                url: next.url.replace(/^http/, "ws"),
                role: "surface",
                surface: { kind: "panel", instance: nextInstance },
                client: { id: nextInstance, platform: "node", version: "0.1.0" },
                profile: "product",
                auth: { credential: staysTokens.token },
              }).catch(() => undefined),
            (client) => client !== undefined,
            AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
            "signed-in person to connect on new leader",
          )
          assert.ok(resumedClient)
          assert.equal(
            resumedClient.productSession?.principalId,
            principal,
            "new leader keeps the same Nessa principalId",
          )

          const fresh = await nextSignIn.refresh()
          const renewed = await resumedClient.calls.connection.refresh({
            identityToken: fresh.token,
          })
          assert.equal(renewed.expiresAt, fresh.expiresAt)

          const goneInstance = `eval-failover-gone-${seed}`
          const refused = await refusalCode(
            NessaClient.connect({
              stage: "ci",
              url: next.url.replace(/^http/, "ws"),
              role: "surface",
              surface: { kind: "panel", instance: goneInstance },
              client: { id: goneInstance, platform: "node", version: "0.1.0" },
              profile: "product",
              auth: { credential: goneTokens.token },
            }).then((client) => {
              client.close()
            }),
          )
          assert.ok(
            refused === "authentication_failed" || refused === "unauthorized",
            `removed person answered ${refused}`,
          )

          added = await signInHostedSession(
            next.url,
            joins,
            wallNow,
            `eval-failover-next-${seed}`,
          )
          assert.ok(added.client.productSession?.principalId)
        } finally {
          resumedClient?.close()
          added?.client.close()
        }
      } finally {
        await cell.close()
      }
    } finally {
      await idp.close()
    }
  },
)
