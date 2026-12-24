import assert from "node:assert/strict"
import {
  gateway,
  nessaClient,
  story,
  waitFor,
  type HostedIdentityProvider,
  type PersonClient,
} from "../../src/index.ts"
import { signInHostedSession, type HostedSession } from "../hosted-window.ts"

let currentIdp: HostedIdentityProvider | undefined

async function changesGroups(client: PersonClient, name: string): Promise<string> {
  return client.calls.organization
    .listGroups()
    .then((listed) =>
      client.calls.organization.createGroup({
        revision: listed.revision,
        parentId: listed.groups[0]!.id,
        name,
      }),
    )
    .then(
      () => "changed",
      (error: { code?: string; message?: string }) =>
        error.code ?? error.message ?? "err",
    )
}

export default story(
  {
    rule: "HOSTED-004",
    scenario: "oidc-token-owned-role-demotion",
    needs: ["world.hosted"],
    world: {
      gateway: gateway.hosted({
        provider: "oidc",
        onIdp: (handle) => {
          currentIdp = handle
        },
      }),
    },
  },
  async ({ world, seed, abort }) => {
    let lead: HostedSession | undefined
    let late: PersonClient | undefined
    try {
      assert.ok(world.gateway, "world has a hosted gateway")
      assert.ok(currentIdp, "hosted gateway exposed its identity provider")
      const idp = currentIdp
      const wallNow = () => world.clock.wallNow()

      idp.member("user_lead", "admin")
      lead = await signInHostedSession(
        world.gateway.url,
        "user_lead",
        wallNow,
        "eval-oidc-demote",
      )
      const before = (await lead.signIn.tokens())?.token
      assert.ok(before, "initial admin token was issued")

      assert.equal(
        await changesGroups(lead.client, `lead ${seed} a`),
        "changed",
        "plain OIDC admin can change groups",
      )

      idp.member("user_lead", "member")
      const changedAt = wallNow()
      await waitFor(
        async () => wallNow() - changedAt >= 1_100,
        (passed) => passed,
        AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
        "second boundary before refreshing demoted OIDC token",
      )

      const demoted = await lead.signIn.refresh()
      await lead.client.calls.connection.refresh({ identityToken: demoted.token })
      assert.notEqual(
        await changesGroups(lead.client, `lead ${seed} b`),
        "changed",
        "demoted plain OIDC admin can no longer change groups",
      )

      const { NessaClient } = await nessaClient()
      late = await NessaClient.connect({
        stage: "ci",
        url: world.gateway.url.replace(/^http/, "ws"),
        role: "surface",
        surface: { kind: "panel", instance: "eval-hosted-late-admin" },
        client: { id: "eval-hosted-late-admin", version: "0.1.0", platform: "node" },
        profile: "product",
        auth: { credential: before },
      })
      assert.notEqual(
        await changesGroups(late, `lead ${seed} c`),
        "changed",
        "older admin token handed in late does not re-promote the demoted user",
      )
    } finally {
      currentIdp = undefined
      try {
        late?.close()
      } catch (error) {
        void error
      }
      try {
        lead?.client.close()
      } catch (error) {
        void error
      }
    }
  },
)
