import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { request } from "node:http"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, css } from "../lib/selectors.mjs"
import { prompt } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "webLogins",
  default: 1,
  what: "times two fresh browsers open the window the gateway serves at its own address, each with its own one-time login code: each signs in once and its code is spent, the cookie is named for the port and bound to the page, a foreign Host is refused, a chat started in the first browser is in the second, and revoking a browser's credential ends only its session",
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

async function signIn(run, context, gateway, failures, which) {
  const minted = await run.client.credentials.loginCode()
  const page = await context.newPage()
  const served = await page.goto(`${gateway.origin}/#login=${minted.code}`, {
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
  return { page, credentialId: minted.credentialId }
}

export default async function webLoginStep(run, step, failures) {
  const gateway = new URL(run.stack.gateway.url)
  if ((await hostRequest(gateway.origin, "/", `evil.example:${gateway.port}`)) !== 403)
    failures.push("the served window answered a request for a foreign Host")
  if ((await hostRequest(gateway.origin, "/", `localhost:${gateway.port}`)) !== 303)
    failures.push("the served window at localhost was not sent to 127.0.0.1")
  const browser = run.page.context().browser()
  const viewport = run.page.viewportSize()
  const contexts = []
  try {
    contexts.push(await browser.newContext({ viewport }))
    const first = await signIn(run, contexts[0], gateway, failures, "first")
    if (failures.length) return
    const before = new Set(await sessionRows(first.page))
    await first.page
      .locator(css.composer)
      .first()
      .fill(prompt(run, STRESS.reply, step, " web"))
    await first.page
      .getByRole(...composerControls.send)
      .first()
      .click({ timeout: 10_000 })
    const started = await waitFor(async () => {
      const made = (await sessionRows(first.page)).filter((id) => !before.has(id))
      return made.length === 1 ? made[0] : undefined
    }, 30_000)
    if (
      (await first.page.evaluate(async () => (await fetch("/output.html")).status)) !==
      200
    )
      failures.push("the served window's output page is not served beside it")
    if (!started) {
      failures.push("the first browser's message started no chat in its list")
      return
    }
    contexts.push(await browser.newContext({ viewport }))
    const second = await signIn(run, contexts[1], gateway, failures, "second")
    const shared = await waitFor(
      async () => (await sessionRows(second.page)).includes(started),
      30_000,
    )
    if (!shared) failures.push("a chat the first browser started is not in the second")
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
