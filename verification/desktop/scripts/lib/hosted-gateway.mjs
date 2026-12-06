/**
 * A hosted organization gateway for the stress check's hosted sign-in
 * steps: a gateway started with `NESSA_IDENTITY_*` pointing at the fake
 * WorkOS-shaped provider (`fake-oidc.mjs`), and clients that sign in to it
 * as a person would, through `@nessa/client`'s `HostedSignIn` (discovery,
 * PKCE code exchange, refresh), and connect with the ID token.
 */
import { startLocalGateway } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { connectClient, scriptedLaunch, waitFor } from "./gateway-stack.mjs"
import { startFakeOidc } from "./fake-oidc.mjs"
import { freePort } from "./server.mjs"

/**
 * Why a sign-in or connection was refused, or `undefined` when it was not
 * a refusal of the credential (no answer, a crash): a check that expects a
 * refusal tells it apart from any other failure.
 */
export function refusalOf(error) {
  if (error?.code === "unauthorized") return "unauthorized"
  const reasons = [
    "authentication_failed",
    "credential_revoked",
    "credential_expired",
    "authorization_lost",
  ]
  if (reasons.includes(error?.closeReason)) return error.closeReason
  return error?.cause ? refusalOf(error.cause) : undefined
}

async function nessaClient() {
  const { register } = await import("tsx/esm/api")
  register()
  return import("@nessa/client")
}

/**
 * Start the provider and a hosted gateway beside it. `ttl` is the ID
 * tokens' lifetime in seconds; `web` a built window the gateway serves;
 * `provider` `workos` (with its directory feed) or `oidc` (tokens only).
 */
export async function startHostedGateway(
  run,
  {
    instance,
    ttl = 300,
    web,
    provider = "workos",
    identity = {},
    environment = {},
    native,
  } = {},
) {
  const idp = await startFakeOidc({ ttl, provider, ...identity })
  const launch = scriptedLaunch(run.stack.agent, { scenario: run.stack.scenario })
  let gateway
  try {
    gateway = await startLocalGateway({
      stage: "ci",
      agent: run.stack.agent,
      port: await freePort(),
      instance,
      agentArgv: launch.command.argv,
      stagedRuntime: launch.command.stagedRuntime,
      semanticArgs: launch.command.semanticArgs,
      model: launch.command.model,
      mcpServers: [],
      signedOut: true,
      ...(native ? { native } : {}),
      environment: { ...idp.environment(), ...environment },
      serverArgs: web ? ["--web", web] : [],
    })
  } catch (error) {
    await idp.close()
    throw error
  }
  return hostedGateway(idp, gateway, instance)
}

/** Clients and checks for a running hosted `gateway` served by `idp`. */
export function hostedGateway(idp, gateway, instance) {
  const opened = []
  const connect = async (user, signIn, url) => {
    const { NessaClient } = await nessaClient()
    const client = await NessaClient.connect({
      stage: "ci",
      url: url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "panel", instance: `${instance}-${user}` },
      client: { id: `${instance}-${user}`, version: "0.1.0", platform: "node" },
      profile: "product",
      credentialSource: signIn.credentialSource(),
    })
    const session = { client, signIn, closedAt: undefined, closedBy: undefined }
    client.onConnectionStateChange((state) => {
      if (state.status === "closed" && session.closedAt === undefined) {
        session.closedAt = Date.now()
        session.closedBy = state.error?.closeReason ?? state.error?.message
      }
    })
    opened.push(client)
    return session
  }
  return {
    idp,
    gateway,
    /** The gateway owner's own client: its own credential still works. */
    owner: () => connectClient(gateway, `${instance}-owner`),
    /**
     * Sign `user` in through the provider (discovery, authorize, code
     * exchange with PKCE) and connect with the ID token. Returns the
     * client, its sign-in, and when the session was refused or closed.
     */
    async signIn(user, { url = gateway.url } = {}) {
      const { HostedSignIn } = await nessaClient()
      const signIn = await HostedSignIn.forGateway(url, { now: () => Date.now() })
      if (!signIn) throw new Error("the gateway does not describe a hosted sign-in")
      const redirect = "http://127.0.0.1:9/callback"
      const pending = await signIn.begin(redirect)
      const authorize = new URL(pending.url)
      authorize.searchParams.set("login_hint", user)
      const approved = await fetch(authorize, { redirect: "manual" })
      const location = approved.headers.get("location")
      if (approved.status !== 302 || !location)
        throw new Error(`the provider answered the sign-in with ${approved.status}`)
      await pending.complete(location)
      return connect(user, signIn, url)
    },
    /**
     * Connect as `user` with tokens they already hold (from a sign-in on
     * another replica of the same deployment).
     */
    async resume(user, tokens, { url = gateway.url } = {}) {
      const { HostedSignIn } = await nessaClient()
      const signIn = await HostedSignIn.forGateway(url, { now: () => Date.now() })
      if (!signIn) throw new Error("the gateway does not describe a hosted sign-in")
      await signIn.hold(tokens)
      return connect(user, signIn, url)
    },
    /**
     * Wait until the leader has read the provider's directory twice since
     * now: what the provider changed before this call is in the registry.
     */
    async applied(ms = 15_000) {
      const from = idp.asked.events
      return waitFor(async () => idp.asked.events >= from + 2, ms)
    },
    /** Wait until `session`'s socket was closed by the gateway, up to `ms`. */
    closed: (session, ms) => waitFor(async () => session.closedAt !== undefined, ms),
    closeClients() {
      for (const client of opened.splice(0)) client.close()
    },
    async close() {
      for (const client of opened.splice(0)) client.close()
      await gateway.stop()
      await idp.close()
    },
  }
}
