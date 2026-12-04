import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { css } from "../lib/selectors.mjs"
import { startHostedGateway } from "../lib/hosted-gateway.mjs"
import { FAKE_OIDC_CLIENT, FAKE_OIDC_ORGANIZATION } from "../lib/fake-oidc.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "hostedSignIns",
  default: 1,
  what: "times a hosted organization gateway signs people in through a fake WorkOS-shaped provider: the gateway describes its provider, a member signs in through it (PKCE code exchange) and connects with the ID token, session.refresh moves the session's end to the new token's, another person's token is refused, the sign-in's token is never handed to another gateway, the gateway's own credential still works, a browser signs in with the ID token and its cookie ends with it, and a person the provider removed is refused",
  after: 350,
}

const DISCOVERY = "/.well-known/nessa-identity"

/** POST /browser/login as the gateway's own page would. */
async function browserLogin(origin, token) {
  const answer = await fetch(`${origin}/browser/login`, {
    method: "POST",
    headers: {
      origin,
      "content-type": "application/json",
      "x-nessa-browser": "1",
    },
    body: JSON.stringify({ token }),
  })
  return { status: answer.status, cookie: answer.headers.get("set-cookie") ?? "" }
}

/**
 * Hosted sign-in (contract 11): the provider decides who is a member and
 * who is an admin; the gateway verifies its ID tokens, keeps one Nessa
 * person per provider user, and follows the provider's directory.
 */
export default async function hostedSignInStep(run, step, failures) {
  const hosted = await startHostedGateway(run, {
    instance: `hosted-sign-in-${step.index ?? 0}`,
    web: run.stack.webDirectory ?? undefined,
  })
  const { idp, gateway } = hosted
  try {
    const described = await fetch(`${gateway.url}${DISCOVERY}`)
    const discovery = described.ok ? await described.json() : undefined
    if (
      discovery?.issuer !== idp.issuer ||
      discovery?.clientId !== FAKE_OIDC_CLIENT ||
      !discovery?.scopes?.includes("openid") ||
      !discovery?.authorizeParameters?.some(
        (each) =>
          each.name === "organization_id" && each.value === FAKE_OIDC_ORGANIZATION,
      )
    )
      failures.push(
        `the hosted gateway describes its sign-in as ${JSON.stringify(discovery)}`,
      )
    if (described.headers.get("cache-control") !== "no-store")
      failures.push("the hosted gateway's sign-in description is cached")
    // The window's own gateway is not hosted: it describes nothing.
    if ((await fetch(`${run.stack.gateway.url}${DISCOVERY}`)).status !== 404)
      failures.push("a gateway with no identity provider describes a hosted sign-in")

    idp.member("user_admin", "admin")
    idp.member("user_member", "member")
    if (!(await hosted.applied()))
      failures.push("the hosted gateway's leader did not read the provider's directory")
    const admin = await hosted.signIn("user_admin")
    const ready = admin.client.productSession
    if (!ready.principalId?.startsWith("ext_principal_"))
      failures.push(`a hosted sign-in became principal ${ready.principalId}`)
    const held = await admin.signIn.tokens()
    if (ready.expiresAt !== held.expiresAt)
      failures.push(
        `a hosted session ends at ${ready.expiresAt}, not its token's expiry ${held.expiresAt}`,
      )
    // The same person signing in again is the same Nessa person.
    const again = await hosted.signIn("user_admin")
    if (again.client.productSession.principalId !== ready.principalId)
      failures.push("signing in again made a second Nessa person for one provider user")
    again.client.close()

    // session.refresh: the session now ends with the new token.
    const before = (await admin.client.auth.session()).expiresAt
    await new Promise((done) => setTimeout(done, 1_100))
    const fresh = await admin.signIn.refresh()
    const renewed = await admin.client.auth.refresh(fresh.idToken)
    if (renewed.expiresAt !== fresh.expiresAt || !(renewed.expiresAt > before))
      failures.push(
        `session.refresh left the session ending at ${renewed.expiresAt} (was ${before})`,
      )
    // Another person's token does not refresh this session.
    const member = await hosted.signIn("user_member")
    const theirs = (await member.signIn.tokens()).idToken
    const refused = await admin.client.auth.refresh(theirs).then(
      () => "accepted",
      (error) => error.code ?? error.message,
    )
    if (refused === "accepted")
      failures.push("session.refresh took another person's token")

    // The token is for this gateway only.
    const source = member.signIn.credentialSource()
    const elsewhere = await source
      .load({
        clientId: "x",
        stage: "ci",
        url: run.stack.gateway.url.replace(/^http/, "ws"),
      })
      .then(
        () => "handed",
        () => "refused",
      )
    if (elsewhere !== "refused")
      failures.push("a hosted sign-in's token was handed to another gateway")

    // The gateway's own credential is still tried first and still works.
    const owner = await hosted.owner()
    if (owner.productSession.principalId?.startsWith("ext_"))
      failures.push("the gateway's own credential signed in as a hosted person")
    owner.close()

    // A browser signs in with the ID token; its cookie ends with the token.
    const origin = new URL(gateway.url).origin
    const browser = await browserLogin(origin, theirs)
    if (browser.status !== 204)
      failures.push(`a browser's hosted sign-in answered ${browser.status}`)
    else {
      const expires = /Expires=([^;]+)/i.exec(browser.cookie)?.[1]
      const maxAge = /Max-Age=(\d+)/i.exec(browser.cookie)?.[1]
      const ends = expires
        ? Date.parse(expires) / 1000
        : maxAge
          ? Date.now() / 1000 + Number(maxAge)
          : Infinity
      const token = (await member.signIn.tokens()).expiresAt
      if (ends > token + 2)
        failures.push(
          `a browser's hosted session outlives its token: cookie ${browser.cookie.replace(/=[^;]{20,}/, "=…")}`,
        )
    }
    if ((await browserLogin(origin, "not-a-token")).status !== 401)
      failures.push("a browser signed in with a token that is not one")

    if (run.stack.webDirectory && run.page) await webSignIn(run, hosted, failures)

    // Removed by the provider: the live session closes and a new sign-in
    // with a still-valid token is refused.
    const token = idp.token("user_member")
    const removedAt = Date.now()
    idp.remove("user_member")
    if (!(await hosted.closed(member, 10_000)))
      failures.push("a person the provider removed kept their session")
    const delay = (member.closedAt ?? Date.now()) - removedAt
    if (admin.closedAt !== undefined)
      failures.push(`removing one person closed another's session (${admin.closedBy})`)
    const { NessaClient } = await import("@nessa/client")
    const late = await NessaClient.connect({
      stage: "ci",
      url: gateway.url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "panel", instance: "hosted-removed" },
      client: { id: "hosted-removed", version: "0.1.0", platform: "node" },
      profile: "product",
      auth: { credential: token },
    }).then(
      (client) => (client.close(), "admitted"),
      () => "refused",
    )
    if (late !== "refused")
      failures.push("a person the provider removed signed in with a token from before")
    log(`hosted sign-in: a removal closed the session in ${delay} ms`)
    if (run.evidence)
      writeFileSync(
        join(run.evidence, `hosted-sign-in-r${step.index ?? 0}.json`),
        JSON.stringify({ removalClosedMs: delay, asked: idp.asked }, null, 2),
      )
  } finally {
    await hosted.close()
  }
}

/**
 * The window the hosted gateway serves signs in through its provider: the
 * page goes to the provider, comes back with a code, exchanges it and signs
 * the origin in with the ID token. No token is left in the address or in
 * the page's storage.
 */
async function webSignIn(run, hosted, failures) {
  const { idp, gateway } = hosted
  idp.member("user_web")
  await hosted.applied()
  idp.signInAs("user_web")
  const origin = new URL(gateway.url).origin
  const browser = run.page.context().browser()
  const context = await browser.newContext({ viewport: run.page.viewportSize() })
  try {
    const page = await context.newPage()
    await page.goto(`${origin}/`, { waitUntil: "domcontentloaded", timeout: 60_000 })
    const check = () =>
      page.evaluate(
        async () =>
          (
            await fetch("/browser/check", {
              method: "POST",
              headers: { "x-nessa-browser": "1" },
            })
          ).status,
      )
    const signedIn = await waitFor(async () => {
      const at = new URL(page.url())
      return (
        at.origin === origin && !at.searchParams.has("code") && (await check()) === 204
      )
    }, 45_000)
    if (!signedIn) {
      failures.push(
        `the hosted gateway's window did not sign in through its provider (at ${page.url()})`,
      )
      return
    }
    await page
      .locator(css.composer)
      .first()
      .waitFor({ timeout: 30_000 })
      .catch(() =>
        failures.push("the hosted gateway's window shows no composer after signing in"),
      )
    const at = new URL(page.url())
    if (at.searchParams.has("state") || at.search !== "?gateway")
      failures.push(`the hosted window kept the provider's answer in ${page.url()}`)
    const stored = await page.evaluate(() =>
      JSON.stringify({ ...window.sessionStorage, ...window.localStorage }),
    )
    if (/eyJ[A-Za-z0-9_-]{10,}\./.test(stored))
      failures.push("the hosted window kept a token in the page's storage")
    if (run.evidence)
      await page
        .screenshot({ path: join(run.evidence, "hosted-web-sign-in.png") })
        .catch(() => {})
  } finally {
    await context.close()
  }
}
