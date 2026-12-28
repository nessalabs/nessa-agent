import { expect, it, vi } from "vitest"
import { hostedAdminSignIn } from "./admin-sign-in"
import { codeOf } from "./enterprise-admin"

const gateway = "https://org.example"
const issuer = "https://id.example"
const asked = { issuer, clientId: "client-1", nonce: "intent-1" }

const json = (body: unknown) => new Response(JSON.stringify(body))

async function fetch(url: string) {
  if (url === `${gateway}/.well-known/nessa-identity`)
    return json({
      issuer,
      clientId: "client-1",
      audience: "org",
      scopes: ["openid"],
      presentedToken: "id_token",
    })
  if (url === `${issuer}/.well-known/openid-configuration`)
    return json({
      issuer,
      authorization_endpoint: `${issuer}/authorize`,
      token_endpoint: `${issuer}/token`,
    })
  if (url === `${issuer}/token`) return json({ id_token: "proof" })
  return new Response("", { status: 404 })
}

function setup(gatewayUrl: string | undefined = gateway) {
  const redirectUri = "http://127.0.0.1:1/callback"
  const back = {
    answer: (_url: string) => {},
    cancel: vi.fn(() => back.stop(new Error("cancelled"))),
    stop: (_error: Error) => {},
  }
  const openInBrowser = vi.fn((url: string) => {
    const state = new URL(url).searchParams.get("state")
    back.answer(`${redirectUri}?code=c&state=${state}`)
  })
  const signIn = hostedAdminSignIn({
    gatewayUrl: () => gatewayUrl,
    now: () => 0,
    openInBrowser,
    fetch,
    hostedReturn: async () => ({
      redirectUri,
      wait: () =>
        new Promise((resolve, reject) => {
          back.answer = resolve
          back.stop = reject
        }),
      cancel: back.cancel,
    }),
  })
  return { signIn, openInBrowser, back }
}

const steps = (stop = new AbortController()) => ({
  signal: stop.signal,
  signingIn: vi.fn(),
  signedIn: vi.fn(),
})

const failure = (run: Promise<unknown>) =>
  run.then(
    () => "answered",
    (error: unknown) => codeOf(error),
  )

it("[ENTORG-033|test|sign-in-names-the-change] opens the provider with the change's nonce and answers its ID token", async () => {
  const { signIn, openInBrowser } = setup()
  const told = steps()
  expect(await signIn(asked, told)).toBe("proof")
  const opened = new URL(openInBrowser.mock.calls[0]?.[0] ?? "")
  expect(opened.origin).toBe(issuer)
  expect(opened.searchParams.get("nonce")).toBe("intent-1")
  expect(told.signingIn).toHaveBeenCalledTimes(1)
  expect(told.signedIn).toHaveBeenCalledTimes(1)
})

it("[ENTORG-033|test|sign-in-cancelled] a cancelled sign-in closes its return and says it was cancelled", async () => {
  const { signIn, openInBrowser, back } = setup()
  openInBrowser.mockImplementation(() => {})
  const stop = new AbortController()
  const told = steps(stop)
  told.signingIn.mockImplementation(() => queueMicrotask(() => stop.abort()))
  expect(await failure(signIn(asked, told))).toBe("cancelled")
  expect(back.cancel).toHaveBeenCalled()
})

it("[ENTORG-033|test|sign-in-cancelled] a change given up before the browser opened opens none", async () => {
  const { signIn, openInBrowser } = setup()
  const stop = new AbortController()
  stop.abort()
  expect(await failure(signIn(asked, steps(stop)))).toBe("cancelled")
  expect(openInBrowser).not.toHaveBeenCalled()
})

it("[ENTORG-033|test|other-provider-refused] never sends anyone to a provider other than the gateway's own", async () => {
  const { signIn, openInBrowser } = setup()
  const other = { ...asked, issuer: "https://other.example" }
  expect(await failure(signIn(other, steps()))).toBe("sign_in_unavailable")
  expect(openInBrowser).not.toHaveBeenCalled()
})

it("says a gateway that signs nobody in has no sign-in, and a failed return failed", async () => {
  const none = setup("https://elsewhere.example")
  expect(await failure(none.signIn(asked, steps()))).toBe("sign_in_unavailable")
  const { signIn, back, openInBrowser } = setup()
  openInBrowser.mockImplementation(() => back.stop(new Error("timed out")))
  expect(await failure(signIn(asked, steps()))).toBe("sign_in_failed")
})
