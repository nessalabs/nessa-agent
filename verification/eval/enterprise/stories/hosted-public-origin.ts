import assert from "node:assert/strict"
import {
  gateway,
  mock,
  person,
  story,
  waitFor,
  waitForDirectorySync,
  type HostedIdentityProvider,
} from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import {
  PUBLIC_HOST,
  startPublicOriginFront,
  type PublicOriginAnswer,
  type PublicOriginFront,
} from "../public-origin-front.ts"

const HSTS = "max-age=31536000"

let currentIdp: HostedIdentityProvider | undefined

function cookieOf(answer: PublicOriginAnswer): string {
  const header = answer.headers["set-cookie"]
  return (Array.isArray(header) ? header[0] : header) ?? ""
}

async function browserLogin(
  front: PublicOriginFront,
  origin: string,
  token: string,
  extra: Readonly<Record<string, string>> = {},
): Promise<PublicOriginAnswer> {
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

export default story(
  {
    rule: "HOSTED-002",
    scenario: "public-origin-tls-cookies-and-window",
    needs: ["world.hosted", "people.window", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.hosted({
        onIdp: (handle) => {
          currentIdp = handle
        },
      }),
      people: {
        owner: person({ role: "owner" }),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    try {
      assert.ok(world.gateway, "world has a hosted gateway")
      assert.ok(currentIdp, "hosted gateway exposed its identity provider")
      const idp = currentIdp
      const front = await startPublicOriginFront()
      try {
        let browser: ReturnType<
          ReturnType<
            Awaited<ReturnType<typeof people.owner.window>>["page"]["context"]
          >["browser"]
        >
        let viewport: ReturnType<
          Awaited<ReturnType<typeof people.owner.window>>["page"]["viewportSize"]
        >
        const baseWindow = await people.owner.window("chromium")
        try {
          browser = baseWindow.page.context().browser()
          viewport = baseWindow.page.viewportSize()
        } finally {
          await baseWindow.close()
        }
        assert.ok(browser, "chromium window has a browser instance")

        await world.server.restart({ env: front.environment() })
        front.forward(world.gateway.url)
        const origin = front.origin
        const gatewayPort = Number(new URL(world.gateway.url).port)

        const windowResponse = await front.send("/?gateway")
        assert.equal(windowResponse.status, 200)
        const policy = String(windowResponse.headers["content-security-policy"] ?? "")
        assert.ok(
          policy.includes(`wss://${PUBLIC_HOST}:${front.port} `) &&
            !/\bws:\/\//.test(policy),
          `public window CSP names wss origin without ws: ${policy}`,
        )
        assert.equal(windowResponse.headers["strict-transport-security"], HSTS)
        const bare = await front.send("/")
        assert.equal(bare.status, 303)
        assert.equal(bare.headers.location, "/?gateway")

        assert.equal((await front.send("/?gateway", { host: "evil.test" })).status, 421)
        assert.equal(
          (await front.send("/connection", { host: "team.fly.dev" })).status,
          421,
        )
        assert.equal(
          (
            await front.send("/?gateway", {
              tls: false,
              port: gatewayPort,
              host: `127.0.0.1:${gatewayPort}`,
            })
          ).status,
          421,
        )
        assert.equal(
          (
            await front.send("/browser/check", {
              method: "POST",
              host: "evil.test",
              headers: {
                origin,
                "x-nessa-browser": "1",
                "x-forwarded-host": `${PUBLIC_HOST}:${front.port}`,
                forwarded: `host=${PUBLIC_HOST}:${front.port};proto=https`,
              },
            })
          ).status,
          421,
        )
        assert.equal((await front.send("/health", { host: "evil.test" })).status, 200)

        idp.member("user_public", "member")
        await waitForDirectorySync(idp, realTimer())
        const token = idp.token("user_public")

        const signedIn = await browserLogin(front, origin, token)
        const cookie = cookieOf(signedIn)
        assert.equal(signedIn.status, 204)
        assert.ok(
          cookie.startsWith("__Host-nessa-session=") &&
            /;\s*Secure/.test(cookie) &&
            /;\s*Path=\//.test(cookie) &&
            !/domain=/i.test(cookie),
          "public origin sets __Host- Secure cookie with Path=/ and no Domain",
        )

        assert.equal((await browserLogin(front, "https://evil.test", token)).status, 403)
        assert.equal(
          (await browserLogin(front, `http://127.0.0.1:${gatewayPort}`, token)).status,
          403,
        )
        const spoofed = await browserLogin(front, origin, token, {
          "x-forwarded-host": "evil.test",
          "x-forwarded-proto": "http",
          "x-forwarded-for": "203.0.113.9",
          forwarded: "host=evil.test;proto=http",
        })
        assert.equal(spoofed.status, 204)
        assert.ok(cookieOf(spoofed).startsWith("__Host-nessa-session="))

        const sessionCookie = cookie.split(";")[0] ?? ""
        const socket = await front.send("/browser/session", {
          headers: {
            origin,
            cookie: sessionCookie,
            connection: "Upgrade",
            upgrade: "websocket",
            "sec-websocket-version": "13",
            "sec-websocket-key": "dGhlIHNhbXBsZSBub25jZQ==",
          },
        })
        assert.equal(socket.status, 101, "browser websocket upgrades on public origin")

        const elsewhere = await front.send("/browser/check", {
          method: "POST",
          tls: false,
          port: gatewayPort,
          host: `127.0.0.1:${gatewayPort}`,
          headers: {
            origin: `http://127.0.0.1:${gatewayPort}`,
            "x-nessa-browser": "1",
            cookie: sessionCookie.replace(
              "__Host-nessa-session",
              `nessa-local-session-${gatewayPort}`,
            ),
          },
        })
        assert.equal(elsewhere.status, 421)

        idp.member("user_public_web", "member")
        await waitForDirectorySync(idp, realTimer())
        idp.signInAs("user_public_web")

        const context = await browser.newContext({
          viewport,
          proxy: { server: front.proxy, bypass: "127.0.0.1,localhost" },
          ignoreHTTPSErrors: true,
        })
        try {
          const page = await context.newPage()
          await page.goto(`${front.origin}/`, {
            waitUntil: "domcontentloaded",
            timeout: 60_000,
          })
          await waitFor(
            async () => {
              const at = new URL(page.url())
              if (at.origin !== front.origin || at.searchParams.has("code")) return false
              const status = await page
                .evaluate(
                  async () =>
                    (
                      await fetch("/browser/check", {
                        method: "POST",
                        headers: { "x-nessa-browser": "1" },
                      })
                    ).status,
                )
                .catch(() => 0)
              return status === 204
            },
            (ok) => ok,
            AbortSignal.any([abort, AbortSignal.timeout(45_000)]),
            "window at public origin to complete hosted sign-in",
          )
          await page
            .locator('textarea[aria-label="Message"]')
            .first()
            .waitFor({ timeout: 30_000 })
          const cookies = await context.cookies(front.origin)
          assert.ok(
            cookies.some((each) => each.name === "__Host-nessa-session" && each.secure),
            "public origin window holds __Host- Secure session cookie",
          )
        } finally {
          await context.close()
        }
      } finally {
        await front.close()
      }
    } finally {
      currentIdp = undefined
    }
  },
)
