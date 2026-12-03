import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { spawnSync } from "node:child_process"
import { request } from "node:http"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { selectedStressConversation } from "../lib/stress-conversation.mjs"
import { prompt } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "webLogins",
  default: 1,
  what: "times two fresh browsers open the window the gateway serves at its own address, the first from the link `nessa web link` prints and the second from a code the desktop window mints, each with its own one-time login code: each signs in once and its code is spent, the cookie is named for the port and bound to the page, a foreign Host is refused, a chat started in the first browser is in the second and in the desktop window, since a browser acts as the desktop window's principal, and revoking a browser's credential ends only its session",
  shuffled: 690,
}

function hostRequest(url, path, host) {
  return new Promise((done, fail) => {
    const target = new URL(path, url)
    const sent = request(
      {
        host: target.hostname,
        port: target.port,
        path: target.pathname,
        headers: { host },
      },
      (answer) => {
        answer.resume()
        answer.on("end", () => done(answer.statusCode))
      },
    )
    sent.on("error", fail)
    sent.end()
  })
}

const browserPost = (page, path, body) =>
  page.evaluate(
    async ({ path, body }) =>
      (
        await fetch(path, {
          method: "POST",
          headers: { "content-type": "application/json", "x-nessa-browser": "1" },
          body: body === undefined ? undefined : JSON.stringify(body),
        })
      ).status,
    { path, body },
  )

const sessionRows = (page) =>
  page
    .locator(`${css.sessionList} [data-session-row]`)
    .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-session-row")))

function cliLink(run, failures) {
  const stack = run.stack.gateway
  const printed = spawnSync(
    stack.executable,
    ["web", "link", "--credential-file", stack.token],
    { env: stack.environment, encoding: "utf8", timeout: 30_000 },
  )
  const link = printed.stdout.trim()
  if (
    printed.status !== 0 ||
    !new RegExp(`^${stack.url}/#login=[0-9a-f]{64}$`).test(link)
  ) {
    failures.push(
      `nessa web link printed ${JSON.stringify(link)} (${printed.stderr.trim()})`,
    )
    return undefined
  }
  return link
}

const credentialIds = async (run) =>
  (await run.client.credentials.list()).credentials.map((each) => each.id)

async function signIn(run, context, gateway, failures, which, link) {
  const before = await credentialIds(run)
  const minted = link
    ? { code: new URL(link).hash.replace("#login=", "") }
    : await run.client.credentials.loginCode()
  const target = link ?? `${gateway.origin}/#login=${minted.code}`
  const page = await context.newPage()
  const served = await page.goto(target, {
    waitUntil: "domcontentloaded",
    timeout: 60_000,
  })
  const policy = served?.headers()["content-security-policy"] ?? ""
  if (!policy.includes(`connect-src 'self' ws://${gateway.host}`))
    failures.push(`the served window's policy is ${JSON.stringify(policy)}`)
  if (served?.headers()["cache-control"] !== "no-store")
    failures.push("the served window's page is cached")
  const signedIn = await waitFor(
    async () => (await browserPost(page, "/browser/check")) === 204,
    30_000,
  )
  if (!signedIn) failures.push(`the login code did not sign the ${which} browser in`)
  await page
    .locator(css.composer)
    .first()
    .waitFor({ timeout: 30_000 })
    .catch(() => failures.push(`the ${which} browser's window shows no composer`))
  const address = new URL(page.url())
  if (address.hash !== "" || address.search !== "?gateway")
    failures.push(`the ${which} browser kept its login code in ${page.url()}`)
  const cookies = await context.cookies(gateway.origin)
  const cookie = cookies.find(
    (each) => each.name === `nessa-local-session-${gateway.port}`,
  )
  if (cookies.length !== 1 || !cookie)
    failures.push(
      `the ${which} browser holds cookies ${cookies.map((each) => each.name)}`,
    )
  else if (!cookie.httpOnly || cookie.secure || cookie.sameSite !== "Strict")
    failures.push(`the ${which} browser's session cookie is ${JSON.stringify(cookie)}`)
  if ((await browserPost(page, "/browser/claim", { code: minted.code })) !== 401)
    failures.push(`the ${which} browser's spent login code signed in again`)
  const added = (await credentialIds(run)).filter((id) => !before.includes(id))
  if (minted.credentialId !== undefined && added.join() !== minted.credentialId)
    failures.push(`the ${which} browser's sign-in added credentials ${added}`)
  if (added.length !== 1)
    failures.push(`the ${which} browser's sign-in added ${added.length} credentials`)
  return { page, credentialId: added[0] }
}

export default async function webLoginStep(run, step, failures) {
  const gateway = new URL(run.stack.gateway.url)
  if ((await hostRequest(gateway.origin, "/", `evil.example:${gateway.port}`)) !== 403)
    failures.push("the served window answered a request for a foreign Host")
  if ((await hostRequest(gateway.origin, "/", `localhost:${gateway.port}`)) !== 303)
    failures.push("the served window at localhost was not sent to 127.0.0.1")
  const browser = run.page.context().browser()
  const viewport = run.page.viewportSize()
  const userAgent = await run.page.evaluate(() => navigator.userAgent)
  const contexts = []
  try {
    contexts.push(await browser.newContext({ viewport, userAgent }))
    const link = cliLink(run, failures)
    if (!link) return
    const first = await signIn(run, contexts[0], gateway, failures, "first", link)
    if (failures.length) return
    const text = prompt(run, STRESS.reply, step, " web")
    await first.page.keyboard.press(keys.newSession)
    const home = first.page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    await home.locator(css.field).fill(text)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const started = await waitFor(
      () => selectedStressConversation(first.page, text),
      30_000,
    )
    if (started) run.checked.push(started)
    if (
      (await first.page.evaluate(async () => (await fetch("/output.html")).status)) !==
      200
    )
      failures.push("the served window's output page is not served beside it")
    if (!started) {
      failures.push("the first browser's message started no chat in its list")
      return
    }
    contexts.push(await browser.newContext({ viewport, userAgent }))
    const second = await signIn(run, contexts[1], gateway, failures, "second")
    const shared = await waitFor(
      async () => (await sessionRows(second.page)).includes(started),
      30_000,
    )
    if (!shared) failures.push("a chat the first browser started is not in the second")
    const desktop = await waitFor(
      async () => (await sessionRows(run.page)).includes(started),
      30_000,
    )
    if (!desktop)
      failures.push("a chat the first browser started is not in the desktop window")
    if (run.evidence)
      await second.page
        .screenshot({
          path: join(run.evidence, `web-login-${run.engine}-r${step.index}.png`),
        })
        .catch((error) => log(`web login screenshot: ${error.message.split("\n")[0]}`))
    const listed = (await run.client.credentials.list()).credentials.map(
      (each) => each.id,
    )
    for (const each of [first, second])
      if (!listed.includes(each.credentialId))
        failures.push(
          `browser credential ${each.credentialId} is not listed for revoking`,
        )
    await run.client.credentials.revoke(first.credentialId)
    const ended = await waitFor(
      async () => (await browserPost(first.page, "/browser/check")) === 401,
      15_000,
    )
    if (!ended) failures.push("revoking the first browser's credential left it signed in")
    if ((await browserPost(second.page, "/browser/check")) !== 204)
      failures.push("revoking the first browser's credential signed the second out")
    await run.client.credentials.revoke(second.credentialId)
  } finally {
    for (const context of contexts) await context.close()
  }
}
