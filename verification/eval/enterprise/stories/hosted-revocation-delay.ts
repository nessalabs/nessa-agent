import assert from "node:assert/strict"
import {
  gateway,
  nessaClient,
  story,
  waitFor,
  waitForDirectorySync,
  type HostedIdentityProvider,
  type PersonClient,
} from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"

const TTL_SECONDS = 8
const EVENT_BOUND_MS = 4_000
const TOKEN_BOUND_MS = 2_500
const BURST = 12
const REVOKED = "authorization_lost"
const EXPIRED = "credential_expired"
const CALLBACK = "http://127.0.0.1:9/callback"

let currentIdp: HostedIdentityProvider | undefined

type TrackedSession = {
  readonly client: PersonClient
  readonly signIn: {
    keepFresh(connection: Pick<PersonClient["connection"], "refresh">): () => void
    tokens(): Promise<{ readonly expiresAt: number } | undefined>
  }
  closedBy?: string
  closedAt?: number
}

async function signInHosted(
  gatewayUrl: string,
  user: string,
  wallNow: () => number,
): Promise<TrackedSession> {
  const { HostedSignIn, connectWindow } = await nessaClient()
  const signIn = await HostedSignIn.forGateway(gatewayUrl, { now: wallNow })
  assert.ok(signIn, "hosted gateway describes hosted sign-in")
  const pending = await signIn.begin(CALLBACK)
  const authorize = new URL(pending.url)
  authorize.searchParams.set("login_hint", user)
  const approved = await fetch(authorize, { redirect: "manual" })
  const location = approved.headers.get("location")
  assert.equal(approved.status, 302)
  assert.ok(location)
  await pending.complete(location)
  const tokens = await signIn.tokens()
  assert.ok(tokens?.token, `hosted sign-in issued token for ${user}`)

  const client = await connectWindow({
    stage: "ci",
    url: gatewayUrl.replace(/^http/, "ws"),
    role: "surface",
    surface: { kind: "panel", instance: `eval-hosted-revocation-${user}` },
    client: {
      id: `eval-hosted-revocation-${user}`,
      version: "0.1.0",
      platform: "node",
    },
    profile: "product",
    credentialSource: signIn.credentialSource(),
  })
  const session: TrackedSession = {
    client,
    signIn,
  }
  client.onConnectionStateChange((state) => {
    if (state.status === "closed" && session.closedAt === undefined) {
      session.closedAt = wallNow()
      const err = state.error as { readonly closeReason?: string } | undefined
      session.closedBy = err?.closeReason ?? state.error?.message
    }
  })
  return session
}

export default story(
  {
    rule: "HOSTED-001",
    scenario: "revocation-and-token-expiry-bounds",
    needs: ["world.hosted"],
    world: {
      gateway: gateway.hosted({
        ttl: TTL_SECONDS,
        onIdp: (handle) => {
          currentIdp = handle
        },
      }),
    },
  },
  async ({ world, abort }) => {
    const sessions: TrackedSession[] = []
    let stopFresh: (() => void) | undefined
    try {
      assert.ok(world.gateway, "world has a hosted gateway")
      assert.ok(currentIdp, "hosted gateway exposed its identity provider")
      const idp = currentIdp
      const wallNow = () => world.clock.wallNow()
      const timer = realTimer()

      const open = async (user: string) => {
        const session = await signInHosted(world.gateway!.url, user, wallNow)
        sessions.push(session)
        return session
      }

      const people = ["removed", "resynced", "expiring", "kept"].map(
        (each) => `user_${each}`,
      )
      const burst = Array.from({ length: BURST }, (_, at) => `user_burst_${at}`)
      for (const user of [...people, ...burst]) idp.member(user)
      await waitForDirectorySync(idp, timer)

      const [removed, expiring, kept] = await Promise.all([
        open("user_removed"),
        open("user_expiring"),
        open("user_kept"),
      ])
      stopFresh = kept.signIn.keepFresh(kept.client.connection)

      const signingIn = Promise.all(burst.map((user) => open(user)))
      const removedAt = wallNow()
      idp.remove("user_removed")
      const burstSessions = await signingIn

      await waitFor(
        async () => removed.closedAt !== undefined,
        (closed) => closed,
        AbortSignal.any([abort, AbortSignal.timeout(EVENT_BOUND_MS * 3)]),
        "removed person's session to close",
      )
      assert.equal(removed.closedBy, REVOKED)
      const eventPathMs = (removed.closedAt ?? wallNow()) - removedAt
      assert.ok(
        eventPathMs <= EVENT_BOUND_MS,
        `removal took ${eventPathMs} ms (bound ${EVENT_BOUND_MS} ms)`,
      )
      assert.equal(
        burstSessions.filter((each) => each.closedAt === undefined).length,
        burstSessions.length,
        "removal does not close unrelated burst sessions",
      )

      const resynced = await open("user_resynced")
      idp.expireEvents()
      const resyncAt = wallNow()
      idp.remove("user_resynced")

      await waitFor(
        async () => resynced.closedAt !== undefined,
        (closed) => closed,
        AbortSignal.any([abort, AbortSignal.timeout(EVENT_BOUND_MS + 1_000)]),
        "resync-removed person's session to close",
      )
      assert.equal(resynced.closedBy, REVOKED)
      assert.ok(
        idp.asked.refused >= 1 && idp.asked.memberships >= 2,
        `leader rebuilt from member list after cursor refusal: ${JSON.stringify(idp.asked)}`,
      )
      const resyncPathMs = (resynced.closedAt ?? wallNow()) - resyncAt
      assert.ok(
        resyncPathMs <= EVENT_BOUND_MS + 1_000,
        `resync removal took ${resyncPathMs} ms`,
      )

      const expiringTokens = await expiring.signIn.tokens()
      assert.ok(expiringTokens, "expiring session has tokens")
      const expiresAt = expiringTokens.expiresAt * 1000
      const expiryBudget = Math.max(0, expiresAt - wallNow()) + TOKEN_BOUND_MS * 3
      await waitFor(
        async () => expiring.closedAt !== undefined,
        (closed) => closed,
        AbortSignal.any([abort, AbortSignal.timeout(expiryBudget)]),
        "unrefreshed session to close at token expiry",
      )
      assert.equal(expiring.closedBy, EXPIRED)
      const tokenPathMs = (expiring.closedAt ?? wallNow()) - expiresAt
      assert.ok(
        tokenPathMs <= TOKEN_BOUND_MS && tokenPathMs >= -1_000,
        `unrefreshed session ended ${tokenPathMs} ms after expiry`,
      )

      const waitAfterFirstEnd = Math.max(0, expiresAt + TOKEN_BOUND_MS - wallNow())
      if (waitAfterFirstEnd > 0) {
        await timer.sleep(waitAfterFirstEnd, abort)
      }
      assert.equal(
        kept.closedAt,
        undefined,
        `session kept fresh stayed open past first token expiry (closedBy=${kept.closedBy})`,
      )
    } finally {
      try {
        stopFresh?.()
      } catch (error) {
        void error
      }
      for (const session of sessions) {
        try {
          session.client.close()
        } catch (error) {
          void error
        }
      }
      currentIdp = undefined
    }
  },
)
