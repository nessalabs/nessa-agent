import { spawn } from "node:child_process"
import { createServer } from "node:http"
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { repoRoot } from "../lib/server.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { css } from "../lib/selectors.mjs"
import { closeSettings, openGateways } from "../lib/stress-shared.mjs"
import { openDevices } from "./gatewayPairing.mjs"
import { showTasks } from "../lib/stress-conversation.mjs"
import { refusalOf, startHostedGateway } from "../lib/hosted-gateway.mjs"
import { FAKE_OIDC_CLIENT, FAKE_OIDC_ORGANIZATION } from "../lib/fake-oidc.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "hostedSignIns",
  default: 1,
  what: "times a hosted organization gateway signs people in through a fake WorkOS-shaped provider: the gateway describes its provider, a member signs in through it (PKCE code exchange) and connects with the ID token, a person whose access token carries no name is named from the provider's user record, session.refresh moves the session's end to the new token's, a refresh the provider rate-limits keeps the sign-in and the next one succeeds, another person's token is refused, the sign-in's token is never handed to another gateway, the phone's Rust path (hosted_phone) signs in into its Keychain, opens over the gateway's WebSocket with the ID token, refreshes, and signs out, the gateway's own credential still works, a browser signs in with the ID token and its cookie ends with it, and a person the provider removed is refused; with a plain OIDC provider (no directory feed) a demotion arrives with the next token and an older token does not undo it",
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
    if (described.headers.get("access-control-allow-origin") !== "*")
      failures.push("a window on another origin cannot read the hosted gateway's sign-in")
    if ((await fetch(`${run.stack.gateway.url}${DISCOVERY}`)).status !== 404)
      failures.push("a gateway with no identity provider describes a hosted sign-in")

    idp.person("user_admin", { name: "Ada Admin" })
    idp.member("user_admin", "admin")
    idp.member("user_member", "member")
    if (!(await hosted.applied()))
      failures.push("the hosted gateway's leader did not read the provider's directory")
    const admin = await hosted.signIn("user_admin")
    const ready = admin.client.productSession
    const named = (await admin.client.shares.candidates()).people.find(
      (each) => each.principalId === ready.principalId,
    )?.displayName
    if (named !== "Ada Admin")
      failures.push(
        `a person whose token carries no name is named ${named}, not the provider's user record`,
      )
    if (!ready.principalId?.startsWith("ext_principal_"))
      failures.push(`a hosted sign-in became principal ${ready.principalId}`)
    const held = await admin.signIn.tokens()
    if (ready.expiresAt !== held.expiresAt)
      failures.push(
        `a hosted session ends at ${ready.expiresAt}, not its token's expiry ${held.expiresAt}`,
      )
    const again = await hosted.signIn("user_admin")
    if (again.client.productSession.principalId !== ready.principalId)
      failures.push("signing in again made a second Nessa person for one provider user")
    again.client.close()

    const before = (await admin.client.auth.session()).expiresAt
    await new Promise((done) => setTimeout(done, 1_100))
    const fresh = await admin.signIn.refresh()
    const renewed = await admin.client.auth.refresh(fresh.token)
    if (renewed.expiresAt !== fresh.expiresAt || !(renewed.expiresAt > before))
      failures.push(
        `session.refresh left the session ending at ${renewed.expiresAt} (was ${before})`,
      )
    idp.throttle(1)
    const throttled = await admin.signIn.refresh().then(
      () => "refreshed",
      (error) => error?.code,
    )
    if (throttled !== "provider_unreachable")
      failures.push(`a rate-limited refresh ended as ${throttled}`)
    if ((await admin.signIn.tokens())?.token !== fresh.token)
      failures.push("a rate-limited refresh forgot the sign-in")
    const after = await admin.signIn.refresh().catch(() => undefined)
    if (!after || after.token === fresh.token)
      failures.push("the refresh after a rate limit did not get a new token")
    const member = await hosted.signIn("user_member")
    const theirs = (await member.signIn.tokens()).token
    const refused = await admin.client.auth.refresh(theirs).then(
      () => "accepted",
      (error) => error.code ?? error.message,
    )
    if (refused === "accepted")
      failures.push("session.refresh took another person's token")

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

    const owner = await hosted.owner()
    if (owner.productSession.principalId?.startsWith("ext_"))
      failures.push("the gateway's own credential signed in as a hosted person")
    owner.close()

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
    if (run.page) await run.exclusive(() => desktopSignIn(run, hosted, failures))
    await cliSignIn(hosted, failures)
    await phoneSignIn(hosted, failures)

    const token = idp.token("user_member")
    const removedAt = Date.now()
    idp.remove("user_member")
    if (!(await hosted.closed(member, 10_000)))
      failures.push("a person the provider removed kept their session")
    else if (member.closedBy !== "authorization_lost")
      failures.push(`a removed person's session closed as ${member.closedBy}`)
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
      (error) => refusalOf(error) ?? `failed: ${error?.message}`,
    )
    if (late !== "authentication_failed" && late !== "unauthorized")
      failures.push(`a removed person's token from before was answered ${late}`)
    log(`hosted sign-in: a removal closed the session in ${delay} ms`)
    if (run.evidence)
      writeFileSync(
        join(run.evidence, `hosted-sign-in-r${step.index ?? 0}.json`),
        JSON.stringify({ removalClosedMs: delay, asked: idp.asked }, null, 2),
      )
  } finally {
    await hosted.close()
  }
  await tokenOwnedRoles(run, step, failures)
}

/** Whether `client` may change the organization's groups, which only an admin may. */
async function changesGroups(client, name) {
  return client.groups
    .list()
    .then((listed) => client.groups.create(listed.revision, listed.groups[0].id, name))
    .then(
      () => "changed",
      (error) => error.code ?? error.message,
    )
}

/**
 * A provider with no directory feed (plain OIDC): the newest token says the
 * person's role, so a demotion at the provider reaches Nessa with the next
 * token, through session.refresh, and a token from before it handed in late
 * does not undo it.
 */
async function tokenOwnedRoles(run, step, failures) {
  const hosted = await startHostedGateway(run, {
    instance: `hosted-oidc-${step.index ?? 0}`,
    provider: "oidc",
  })
  const { idp } = hosted
  try {
    idp.member("user_lead", "admin")
    const lead = await hosted.signIn("user_lead")
    const before = (await lead.signIn.tokens()).token
    const asAdmin = await changesGroups(lead.client, `lead ${step.index ?? 0} a`)
    if (asAdmin !== "changed")
      failures.push(`a plain OIDC admin could not change groups: ${asAdmin}`)
    idp.member("user_lead", "member")
    await new Promise((done) => setTimeout(done, 1_100))
    const demoted = await lead.signIn.refresh()
    await lead.client.auth.refresh(demoted.token)
    const asMember = await changesGroups(lead.client, `lead ${step.index ?? 0} b`)
    if (asMember === "changed")
      failures.push("a plain OIDC admin the provider demoted still changed groups")
    const { NessaClient } = await import("@nessa/client")
    const late = await NessaClient.connect({
      stage: "ci",
      url: hosted.gateway.url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "panel", instance: "hosted-late-admin" },
      client: { id: "hosted-late-admin", version: "0.1.0", platform: "node" },
      profile: "product",
      auth: { credential: before },
    })
    const afterLate = await changesGroups(late, `lead ${step.index ?? 0} c`)
    if (afterLate === "changed")
      failures.push(
        "an admin token from before the demotion, handed in late, made them admin again",
      )
    late.close()
    lead.client.close()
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

/**
 * The desktop window joins the hosted gateway from Devices › Add device ›
 * Organization: it reads the gateway's provider, the person signs in in
 * their browser (a tab here; the app uses a loopback port), the window takes
 * the provider's answer back on its own return page, and the gateway is
 * added and connects with the provider's tokens.
 */
/**
 * The app's loopback return (`src-tauri/src/hosted_sign_in.rs`), played by
 * this process: a port per sign-in that answers the provider's redirect
 * with the signed-in page and hands the address back to the window.
 */
const loopbacks = new Map()
const withLoopback = new WeakSet()

async function hostedSignInHost(command, { port }) {
  if (command === "hosted_sign_in_listen") {
    let answer
    const answered = new Promise((resolve, reject) => (answer = { resolve, reject }))
    answered.catch(() => {})
    const server = createServer((request, response) => {
      if (request.method !== "GET" || !request.url.startsWith("/callback")) {
        response.writeHead(404).end()
        return
      }
      response
        .writeHead(200, { "content-type": "text/html; charset=utf-8" })
        .end("<p>You are signed in. You can close this tab and go back to Nessa.</p>")
      answer.resolve(`http://127.0.0.1:${server.address().port}${request.url}`)
    })
    await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve))
    loopbacks.set(server.address().port, { server, answered, answer })
    return server.address().port
  }
  const held = loopbacks.get(port)
  if (!held) throw "not-listening"
  if (command === "hosted_sign_in_cancel") held.answer.reject("cancelled")
  try {
    return await held.answered
  } finally {
    loopbacks.delete(port)
    held.server.close()
  }
}

export async function desktopSignIn(
  run,
  hosted,
  failures,
  { user = "user_desktop", keep = false } = {},
) {
  const { idp, gateway } = hosted
  const page = run.page
  if (!withLoopback.has(page)) {
    await page.exposeFunction("__fakeHostedSignIn", hostedSignInHost)
    withLoopback.add(page)
  }
  idp.member(user)
  await hosted.applied()
  idp.signInAs(user)
  await openDevices(page)
  const shot = (name) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `hosted-desktop-${name}.png`) })
          .catch(() => {})
      : undefined
  await page.locator(css.devicesAddAction).click()
  await page.locator(css.devicesOrganizationTile).waitFor()
  await shot("add")
  await page.locator(css.devicesOrganizationTile).click()
  await page.locator(css.organizationAddress).fill(gateway.url)
  await page.getByRole("button", { name: "Continue", exact: true }).click()
  const signIn = page.locator(css.organizationSignIn)
  if (
    !(await signIn.waitFor({ timeout: 15_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push(
      `Add device › Organization did not offer the provider's sign-in: ${await page.locator(css.organizationPage).textContent()}`,
    )
    return
  }
  await shot("ready")
  if (!(await signIn.textContent()).includes(new URL(idp.issuer).host))
    failures.push(`the organization sign-in names ${await signIn.textContent()}`)
  await page.evaluate((base) => {
    window.__hostedHanded = null
    window.__hostedClick = HTMLAnchorElement.prototype.click
    HTMLAnchorElement.prototype.click = function () {
      if (this.href.startsWith(base)) window.__hostedHanded = this.href
      else window.__hostedClick.call(this)
    }
  }, idp.issuer)
  let address = null
  try {
    await signIn.click()
    await waitFor(
      async () => (address = await page.evaluate(() => window.__hostedHanded)),
      15_000,
    )
  } finally {
    await page
      .evaluate(() => (HTMLAnchorElement.prototype.click = window.__hostedClick))
      .catch(() => {})
  }
  if (!address) {
    failures.push("signing in to the organization opened no browser page")
    return
  }
  const browser = await page.context().newPage()
  await browser.goto(address, { waitUntil: "domcontentloaded" }).catch(() => {})
  await browser.waitForLoadState("domcontentloaded").catch(() => {})
  const said = await waitFor(
    async () =>
      (await browser.textContent("body").catch(() => "")).includes("You are signed in"),
    20_000,
  )
  if (!said)
    failures.push(
      `the provider's return page says ${await browser.textContent("body").catch(() => "")}`,
    )
  if (new URL(browser.url()).searchParams.has("id_token"))
    failures.push("the provider's answer carried a token in the address")
  await browser.close().catch(() => {})
  const added = await waitFor(
    async () => (await page.locator(css.organizationPage).count()) === 0,
    30_000,
  )
  if (!added) {
    failures.push(
      `the organization was not added: ${await page.locator(css.organizationPage).textContent()}`,
    )
    return
  }
  await openGateways(page)
  const row = page.locator(
    `[data-gateway-url^="ws://127.0.0.1:${new URL(gateway.url).port}"]`,
  )
  const connected = await waitFor(
    async () =>
      (await row.getAttribute("data-gateway-status").catch(() => null)) === "connected",
    30_000,
  )
  if (!connected)
    failures.push(
      `the organization's gateway is ${await row.getAttribute("data-gateway-status").catch(() => "not listed")} in Settings › Gateways`,
    )
  if (run.evidence)
    await page
      .screenshot({ path: join(run.evidence, "hosted-desktop-added.png") })
      .catch(() => {})
  if (keep) {
    await closeSettings(page).catch(() => {})
    return connected
  }
  const remove = row.getByRole("button", { name: "Remove" })
  if (await remove.count()) await remove.click().catch(() => {})
  await closeSettings(page).catch(() => {})
  await showTasks(page)
}

/**
 * The phone's Rust path (nessa-device-client's `NativeHostedGateway`, run
 * by the `hosted_phone` example): sign in through the provider into a
 * Keychain stand-in, open a product session over the gateway's WebSocket
 * with the ID token, `session.refresh` it, sign out, and find no sign-in.
 */
async function phoneSignIn(hosted, failures) {
  const bin = join(repoRoot, "target/debug/examples/hosted_phone")
  if (!existsSync(bin)) {
    failures.push(
      "the phone example is not built (cargo build -p nessa-device-client --example hosted_phone)",
    )
    return
  }
  const { code, out, err } = await new Promise((resolve) => {
    const child = spawn(bin, [hosted.gateway.url, "user_member"])
    let out = ""
    let err = ""
    child.stdout.on("data", (chunk) => (out += chunk))
    child.stderr.on("data", (chunk) => (err += chunk))
    const timer = setTimeout(() => child.kill("SIGKILL"), 60_000)
    child.on("close", (code) => {
      clearTimeout(timer)
      resolve({ code, out, err })
    })
  })
  const line = out.trim().split("\n").at(-1) ?? ""
  let phone
  try {
    phone = JSON.parse(line)
  } catch {
    failures.push(
      `the phone's hosted sign-in exited ${code}: ${out} ${err}`.slice(0, 600),
    )
    return
  }
  const expect = (what, actual, wanted) => {
    if (actual !== wanted)
      failures.push(
        `the phone's ${what} was ${JSON.stringify(actual)}, not ${JSON.stringify(wanted)}`,
      )
  }
  expect("sign-in before signing in", phone.signedInBefore, "Ok(false)")
  expect("sign-in", phone.signIn, "Ok(())")
  expect("sign-in after signing in", phone.signedInAfter, "Ok(true)")
  expect("Keychain holding the token", phone.keychainHoldsToken, true)
  if (!(phone.refreshDueInMs > 0))
    failures.push(`a fresh phone sign-in is due a refresh in ${phone.refreshDueInMs} ms`)
  if (!phone.principalId?.startsWith("ext_principal_"))
    failures.push(
      `the phone's hosted session opened as ${JSON.stringify(phone)}`.slice(0, 600),
    )
  expect("session.refresh", phone.refresh?.ok, true)
  expect("sign-out", phone.signOut, "Ok(())")
  expect("connection after signing out", phone.openAfterSignOut, "SignedOut")
}

/** Run the gateway's CLI in `environment`; `onError` hears its stderr as it comes. */
function nessa(gateway, environment, args, onError = () => {}) {
  return new Promise((resolve) => {
    const child = spawn(gateway.executable, args, { env: environment })
    let out = ""
    let err = ""
    child.stdout.on("data", (chunk) => (out += chunk))
    child.stderr.on("data", (chunk) => {
      err += chunk
      onError(err)
    })
    const timer = setTimeout(() => child.kill("SIGKILL"), 60_000)
    child.on("close", (code) => {
      clearTimeout(timer)
      resolve({ code, out, err })
    })
  })
}

/**
 * The CLI signs in as a person on another computer would: `nessa login`
 * prints the provider's address, the browser's trip through the provider
 * lands on the CLI's loopback port, and `nessa call --gateway` then reaches
 * the hosted gateway with the kept token. `nessa logout` forgets it.
 */
async function cliSignIn(hosted, failures) {
  const { idp, gateway } = hosted
  const home = mkdtempSync(join(tmpdir(), "nessa-hosted-cli-"))
  const environment = {
    ...gateway.environment,
    NESSA_DATA_DIR: home,
    NESSA_INSTANCE: "hosted-cli",
  }
  try {
    idp.member("user_cli")
    await hosted.applied()
    idp.signInAs("user_cli")
    let visited = false
    const login = nessa(gateway, environment, ["login", gateway.url], (err) => {
      const address = err.match(/https?:\/\/\S+\/oauth2\/authorize\S*/)?.[0]
      if (!address || visited) return
      visited = true
      void (async () => {
        const at = await fetch(address, { redirect: "manual" })
        const back = at.headers.get("location")
        if (!back?.startsWith("http://127.0.0.1:"))
          failures.push(`the provider sent the CLI's sign-in to ${back}`)
        else await fetch(back)
      })().catch((error) => failures.push(`the CLI's sign-in trip failed: ${error}`))
    })
    const signedIn = await login
    if (signedIn.code !== 0 || !visited) {
      failures.push(`nessa login exited ${signedIn.code}: ${signedIn.err.trim()}`)
      return
    }
    const call = ["call", "server.health", "--params", "{}", "--gateway", gateway.url]
    const healthy = await nessa(gateway, environment, call)
    if (healthy.code !== 0 || JSON.parse(healthy.out || "{}").ok !== true)
      failures.push(`nessa call --gateway exited ${healthy.code}: ${healthy.err.trim()}`)
    const other = await nessa(gateway, environment, [
      "call",
      "server.health",
      "--params",
      "{}",
      "--gateway",
      `http://localhost:${new URL(gateway.url).port}`,
    ])
    if (other.code === 0 || !other.err.includes("nessa login"))
      failures.push(
        `another gateway address was answered ${other.code}: ${other.err.trim()}`,
      )
    await nessa(gateway, environment, ["logout", gateway.url])
    const after = await nessa(gateway, environment, call)
    if (after.code === 0 || !after.err.includes("nessa login"))
      failures.push(`nessa call after logout exited ${after.code}: ${after.err.trim()}`)
  } finally {
    rmSync(home, { recursive: true, force: true })
  }
}
