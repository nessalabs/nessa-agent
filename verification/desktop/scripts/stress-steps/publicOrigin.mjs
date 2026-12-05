import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { startHostedGateway } from "../lib/hosted-gateway.mjs"
import { css } from "../lib/selectors.mjs"
import { PUBLIC_HOST, startPublicOrigin } from "../stress-fixtures/publicOrigin.mjs"

export const plan = {
  knob: "publicOrigins",
  default: 1,
  what: "times a hosted gateway is served at a public https origin behind a TLS front (NESSA_PUBLIC_ORIGIN): the window is served with HSTS and a CSP naming wss://<origin>, a browser login sets a __Host- Secure cookie, a cookie route from another Origin is refused, every other Host answers 421 except /health, spoofed X-Forwarded-* headers change no answer, the browser socket opens on the public origin, a public session is never answered on a loopback address, and the window signs in through its provider at https://<origin>/?gateway",
  after: 351,
}

const HSTS = "max-age=31536000"

function cookieOf(answer) {
  const header = answer.headers["set-cookie"]
  return (Array.isArray(header) ? header[0] : header) ?? ""
}

async function login(front, origin, token, extra = {}) {
  return front.send("/browser/login", {
    method: "POST",
    headers: {
      origin,
      "content-type": "application/json",
      "x-nessa-browser": "1",
      ...extra,
    },
    body: JSON.stringify({ token }),
  })
}

export default async function publicOriginStep(run, step, failures) {
  const front = await startPublicOrigin()
  let hosted
  try {
    hosted = await startHostedGateway(run, {
      instance: `public-origin-${step.index ?? 0}`,
      web: run.stack.webDirectory ?? undefined,
      environment: front.environment(),
    })
    front.forward(hosted.gateway.url)
    const { idp, gateway } = hosted
    const origin = front.origin
    const gatewayPort = Number(new URL(gateway.url).port)

    const window = await front.send("/?gateway")
    if (run.stack.webDirectory) {
      const policy = window.headers["content-security-policy"] ?? ""
      if (window.status !== 200)
        failures.push(`the public window answered ${window.status}`)
      else if (
        !policy.includes(`wss://${PUBLIC_HOST}:${front.port} `) ||
        /\bws:\/\//.test(policy)
      )
        failures.push(
          `the public window's policy does not name its wss origin: ${policy}`,
        )
      if (window.headers["strict-transport-security"] !== HSTS)
        failures.push("the public window is served without HSTS")
      const bare = await front.send("/")
      if (bare.status !== 303 || bare.headers.location !== "/?gateway")
        failures.push(`the public origin's bare address answered ${bare.status}`)
    }

    for (const [label, answer, expected] of [
      ["Host evil.test", await front.send("/?gateway", { host: "evil.test" }), 421],
      ["Host team.fly.dev", await front.send("/session", { host: "team.fly.dev" }), 421],
      [
        "the loopback address",
        await front.send("/?gateway", {
          tls: false,
          port: gatewayPort,
          host: `127.0.0.1:${gatewayPort}`,
        }),
        421,
      ],
      [
        "a spoofed X-Forwarded-Host",
        await front.send("/browser/check", {
          method: "POST",
          host: "evil.test",
          headers: {
            origin,
            "x-nessa-browser": "1",
            "x-forwarded-host": `${PUBLIC_HOST}:${front.port}`,
            forwarded: `host=${PUBLIC_HOST}:${front.port};proto=https`,
          },
        }),
        421,
      ],
      [
        "/health on Host evil.test",
        await front.send("/health", { host: "evil.test" }),
        200,
      ],
    ])
      if (answer.status !== expected)
        failures.push(
          `the public gateway answered ${label} with ${answer.status}, not ${expected}`,
        )

    idp.member("user_public", "member")
    await hosted.applied()
    const token = idp.token("user_public")
    const signedIn = await login(front, origin, token)
    const cookie = cookieOf(signedIn)
    if (signedIn.status !== 204)
      failures.push(`a browser login on the public origin answered ${signedIn.status}`)
    else if (
      !cookie.startsWith("__Host-nessa-session=") ||
      !/;\s*Secure/.test(cookie) ||
      !/;\s*Path=\//.test(cookie) ||
      /domain=/i.test(cookie)
    )
      failures.push(
        `the public origin's session cookie is ${cookie.replace(/=[0-9a-f]{64}/, "=…")}`,
      )
    const foreign = await login(front, "https://evil.test", token)
    if (foreign.status !== 403)
      failures.push(`a cookie route from another Origin answered ${foreign.status}`)
    const loopbackPage = await login(front, `http://127.0.0.1:${gatewayPort}`, token)
    if (loopbackPage.status !== 403)
      failures.push(
        `a loopback page's login on the public origin answered ${loopbackPage.status}`,
      )
    const spoofed = await login(front, origin, token, {
      "x-forwarded-host": "evil.test",
      "x-forwarded-proto": "http",
      "x-forwarded-for": "203.0.113.9",
      forwarded: "host=evil.test;proto=http",
    })
    if (spoofed.status !== 204 || !cookieOf(spoofed).startsWith("__Host-nessa-session="))
      failures.push(
        `spoofed forwarded headers changed a public login to ${spoofed.status}`,
      )

    const session = cookie.split(";")[0]
    const socket = await front.send("/browser/session", {
      headers: {
        origin,
        cookie: session,
        connection: "Upgrade",
        upgrade: "websocket",
        "sec-websocket-version": "13",
        "sec-websocket-key": "dGhlIHNhbXBsZSBub25jZQ==",
      },
    })
    if (socket.status !== 101)
      failures.push(`the browser socket on the public origin answered ${socket.status}`)
    const elsewhere = await front.send("/browser/check", {
      method: "POST",
      tls: false,
      port: gatewayPort,
      host: `127.0.0.1:${gatewayPort}`,
      headers: {
        origin: `http://127.0.0.1:${gatewayPort}`,
        "x-nessa-browser": "1",
        cookie: session.replace(
          "__Host-nessa-session",
          `nessa-local-session-${gatewayPort}`,
        ),
      },
    })
    if (elsewhere.status !== 421)
      failures.push(
        `the public gateway answered a session cookie on its loopback address with ${elsewhere.status}, not 421`,
      )

    if (run.stack.webDirectory && run.page) await webSignIn(run, hosted, front, failures)
  } finally {
    await hosted?.close()
    await front.close()
  }
}

async function webSignIn(run, hosted, front, failures) {
  const { idp } = hosted
  idp.member("user_public_web")
  await hosted.applied()
  idp.signInAs("user_public_web")
  const browser = run.page.context().browser()
  const context = await browser.newContext({
    viewport: run.page.viewportSize(),
    proxy: { server: front.proxy, bypass: "127.0.0.1,localhost" },
    ignoreHTTPSErrors: true,
  })
  try {
    const page = await context.newPage()
    const errors = []
    page.on("console", (message) => {
      if (message.type() === "error") errors.push(message.text().slice(0, 300))
    })
    page.on("requestfailed", (request) =>
      errors.push(`${request.url().slice(0, 120)} ${request.failure()?.errorText}`),
    )
    await page.goto(`${front.origin}/`, {
      waitUntil: "domcontentloaded",
      timeout: 60_000,
    })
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
        at.origin === front.origin &&
        !at.searchParams.has("code") &&
        (await check().catch(() => 0)) === 204
      )
    }, 45_000)
    if (!signedIn) {
      failures.push(
        `the window at the public origin did not sign in (at ${page.url()}): ${errors.slice(0, 4).join(" | ")}`,
      )
      return
    }
    await page
      .locator(css.composer)
      .first()
      .waitFor({ timeout: 30_000 })
      .catch(() => failures.push("the window at the public origin shows no composer"))
    const cookies = await context.cookies(front.origin)
    if (!cookies.some((each) => each.name === "__Host-nessa-session" && each.secure))
      failures.push(
        "the window at the public origin holds no __Host- Secure session cookie",
      )
    if (run.evidence)
      await page
        .screenshot({ path: join(run.evidence, "public-origin-window.png") })
        .catch(() => {})
  } finally {
    await context.close()
  }
}
