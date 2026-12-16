import assert from "node:assert/strict"
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import {
  gateway,
  mock,
  nessaClient,
  person,
  story,
  systemProcesses,
  waitFor,
  waitForDirectorySync,
  type HostedIdentityProvider,
} from "../../src/index.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { HOSTED_OIDC_CLIENT, HOSTED_OIDC_ORGANIZATION } from "../../src/hosted-oidc.ts"
import { realTimer } from "../../src/time.ts"
import {
  desktopSignInToOrg,
  signInHostedSession,
  type HostedSession,
} from "../hosted-window.ts"

const WORKOS_MEMBER_NAME = "Jordan WorkOS"
const UI_TIMEOUT_MS = 45_000

let currentIdp: HostedIdentityProvider | undefined

function refusalOf(error: unknown): string | undefined {
  const err = error as
    | {
        readonly closeReason?: string
        readonly code?: string
        readonly message?: string
      }
    | undefined
  return err?.closeReason ?? err?.code ?? err?.message
}

async function browserLogin(
  origin: string,
  token: string,
): Promise<{ readonly status: number; readonly cookie: string }> {
  const response = await fetch(`${origin}/browser/login`, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      origin,
      "x-nessa-browser": "1",
    },
    body: JSON.stringify({ token }),
  })
  return { status: response.status, cookie: response.headers.get("set-cookie") ?? "" }
}

export default story(
  {
    rule: "HOSTED-003",
    scenario: "hosted-sign-in-workos-surfaces-and-removal",
    needs: ["world.hosted", "world.window.chromium", "world.window.host", "agent.mock"],
    world: {
      gateway: gateway.hosted({
        onIdp: (handle) => {
          currentIdp = handle
        },
      }),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const sessions: HostedSession[] = []
    try {
      assert.ok(world.gateway, "world has a hosted gateway")
      assert.ok(currentIdp, "hosted gateway exposed its identity provider")
      const idp = currentIdp
      const gatewayUrl = world.gateway.url
      const origin = new URL(gatewayUrl).origin
      const wallNow = () => world.clock.wallNow()
      const timer = realTimer()

      const described = await fetch(`${gatewayUrl}/.well-known/nessa-identity`)
      assert.equal(described.status, 200)
      const discovery = (await described.json()) as {
        issuer?: string
        clientId?: string
        authorizeParameters?: readonly { name?: string; value?: string }[]
      }
      assert.equal(discovery.issuer, idp.issuer)
      assert.equal(discovery.clientId, HOSTED_OIDC_CLIENT)
      assert.ok(
        discovery.authorizeParameters?.some(
          (param) =>
            param.name === "organization_id" && param.value === HOSTED_OIDC_ORGANIZATION,
        ),
      )

      idp.member("user_admin", "admin")
      idp.person("user_member", { name: WORKOS_MEMBER_NAME })
      idp.member("user_member", "member")
      await waitForDirectorySync(idp, timer)

      const strangerRefused = await signInHostedSession(
        gatewayUrl,
        "user_stranger",
        wallNow,
        "eval-hosted-stranger",
      ).then(
        (session) => {
          session.client.close()
          return "admitted"
        },
        (error) => refusalOf(error) ?? "refused",
      )
      assert.notEqual(strangerRefused, "admitted", "stranger is refused")

      const admin = await signInHostedSession(
        gatewayUrl,
        "user_admin",
        wallNow,
        "eval-hosted",
      )
      sessions.push(admin)
      const member = await signInHostedSession(
        gatewayUrl,
        "user_member",
        wallNow,
        "eval-hosted",
      )
      sessions.push(member)

      assert.ok(admin.client.productSession?.principalId?.startsWith("ext_principal_"))
      assert.ok(member.client.productSession?.principalId?.startsWith("ext_principal_"))
      const memberId = member.client.productSession!.principalId!
      const directory = await admin.client.shares.candidates()
      const listedMember = directory.people.find((each) => each.principalId === memberId)
      assert.equal(
        listedMember?.displayName,
        WORKOS_MEMBER_NAME,
        "WorkOS user record supplies member display name",
      )

      const refreshed = await member.signIn.refresh()
      await member.client.auth.refresh(refreshed.token)
      const crossRefresh = await admin.client.auth.refresh(refreshed.token).then(
        () => "accepted",
        (error) => refusalOf(error) ?? "refused",
      )
      assert.notEqual(
        crossRefresh,
        "accepted",
        "session.refresh refuses another person's token",
      )

      const elsewhere = await member.signIn
        .credentialSource()
        .load({
          clientId: "x",
          stage: "ci",
          url: "ws://127.0.0.1:1",
        })
        .then(
          () => "handed",
          () => "refused",
        )
      assert.equal(
        elsewhere,
        "refused",
        "hosted credential is not handed to other gateway",
      )

      const { NessaClient } = await nessaClient()
      const ownerClient = await NessaClient.connect({
        stage: "ci",
        url: gatewayUrl.replace(/^http/, "ws"),
        role: "surface",
        surface: { kind: "panel", instance: "eval-hosted-owner" },
        client: { id: "eval-hosted-owner", version: "0.1.0", platform: "node" },
        profile: "product",
        auth: { credential: readFileSync(world.gateway.ownerTokenFile, "utf8").trim() },
      })
      try {
        assert.equal(
          ownerClient.productSession?.principalId?.startsWith("ext_"),
          false,
          "gateway owner credential does not sign in as a hosted person",
        )
      } finally {
        ownerClient.close()
      }

      const browser = await browserLogin(origin, refreshed.token)
      assert.equal(browser.status, 204)
      const expiresMatch = /Expires=([^;]+)/i.exec(browser.cookie)?.[1]
      const maxAgeMatch = /Max-Age=(\d+)/i.exec(browser.cookie)?.[1]
      const ends = expiresMatch
        ? Date.parse(expiresMatch) / 1000
        : maxAgeMatch
          ? wallNow() / 1000 + Number(maxAgeMatch)
          : Infinity
      const tokenExpiry = (await member.signIn.tokens())?.expiresAt ?? 0
      assert.ok(ends <= tokenExpiry + 2, "browser cookie does not outlive ID token")
      assert.equal((await browserLogin(origin, "not-a-token")).status, 401)

      const ownerWindow = await people.owner.window(undefined, { host: "desktop" })
      try {
        idp.member("user_web")
        await waitForDirectorySync(idp, timer)
        idp.signInAs("user_web")

        const browserInstance = ownerWindow.page.context().browser()
        assert.ok(browserInstance, "Chromium browser is available")
        const webContext = await browserInstance.newContext({
          viewport: ownerWindow.page.viewportSize() ?? undefined,
        })
        try {
          const webPage = await webContext.newPage()
          await webPage.goto(`${origin}/`, {
            waitUntil: "domcontentloaded",
            timeout: 60_000,
          })
          await waitFor(
            async () => {
              const at = new URL(webPage.url())
              if (at.origin !== origin || at.searchParams.has("code")) {
                return { ok: false, url: at.href }
              }
              try {
                const status = await webPage.evaluate(
                  async () =>
                    (
                      await fetch("/browser/check", {
                        method: "POST",
                        headers: { "x-nessa-browser": "1" },
                      })
                    ).status,
                )
                return { ok: status === 204, status }
              } catch (error) {
                return {
                  ok: false,
                  error: error instanceof Error ? error.message : String(error),
                }
              }
            },
            (read) => read.ok,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            "hosted web window to sign in through OIDC",
          )
          await webPage.locator("[data-pane-key] textarea").first().waitFor({
            timeout: 30_000,
          })
          const at = new URL(webPage.url())
          assert.equal(at.searchParams.has("state"), false)
          assert.equal(at.search, "?gateway")
          const stored = await webPage.evaluate(() =>
            JSON.stringify({ ...window.sessionStorage, ...window.localStorage }),
          )
          assert.equal(
            /eyJ[A-Za-z0-9_-]{10,}\./.test(stored),
            false,
            "no JWT token left in web storage",
          )
        } finally {
          await webContext.close()
        }

        await desktopSignInToOrg(
          ownerWindow.page,
          gatewayUrl,
          idp,
          { user: "user_desktop", keep: false },
          abort,
        )
      } finally {
        await ownerWindow.close()
      }

      const cliHome = mkdtempSync(join(tmpdir(), "nessa-eval-hosted-cli-"))
      try {
        const processes = systemProcesses()
        const cliEnv: Record<string, string> = {
          PATH: process.env.PATH ?? "",
          HOME: cliHome,
          NESSA_STAGE: "ci",
          NESSA_DATA_DIR: cliHome,
          NESSA_INSTANCE: "eval-hosted-cli",
        }
        idp.member("user_cli")
        await waitForDirectorySync(idp, timer)
        idp.signInAs("user_cli")

        const gatewayBin =
          process.env.NESSA_EVAL_BINARY ??
          process.env.MCP_LIVE_NESSA ??
          join(repoRoot, "target/debug/nessa")
        const loginChild = processes.spawn({
          command: gatewayBin,
          args: ["login", gatewayUrl],
          env: cliEnv,
          tag: "eval-hosted-cli-login",
        })
        try {
          const authorizeUrl = await waitFor(
            async () => {
              const match = loginChild
                .output()
                .match(/https?:\/\/\S+\/oauth2\/authorize\S*/)
              return match?.[0] ?? null
            },
            (value) => typeof value === "string",
            AbortSignal.any([abort, AbortSignal.timeout(20_000)]),
            "nessa login to print authorize URL",
          )
          assert.ok(authorizeUrl)
          const at = await fetch(authorizeUrl, { redirect: "manual" })
          const back = at.headers.get("location") ?? ""
          assert.ok(back.startsWith("http://127.0.0.1:"))
          await fetch(back)
          const loginExit = await loginChild.exited
          assert.equal(
            loginExit.code,
            0,
            `nessa login exited cleanly:\n${loginChild.output()}`,
          )
        } finally {
          if (loginChild.exitStatus() === undefined && loginChild.pid > 0) {
            processes.signalGroup(loginChild.pid, "SIGKILL")
            await loginChild.exited
          }
        }

        const callArgs = [
          "call",
          "server.health",
          "--params",
          "{}",
          "--gateway",
          gatewayUrl,
        ]
        const healthy = await processes.runUntil(
          {
            command: gatewayBin,
            args: callArgs,
            env: cliEnv,
            tag: "eval-hosted-cli-call",
          },
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        )
        assert.equal(healthy.status, 0)
        assert.equal((JSON.parse(healthy.stdout || "{}") as { ok?: boolean }).ok, true)

        const otherHost = await processes.runUntil(
          {
            command: gatewayBin,
            args: [
              "call",
              "server.health",
              "--params",
              "{}",
              "--gateway",
              `http://localhost:${new URL(gatewayUrl).port}`,
            ],
            env: cliEnv,
            tag: "eval-hosted-cli-other",
          },
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        )
        assert.notEqual(otherHost.status, 0)
        assert.ok(otherHost.stderr.includes("nessa login"))

        await processes.runUntil(
          {
            command: gatewayBin,
            args: ["logout", gatewayUrl],
            env: cliEnv,
            tag: "eval-hosted-cli-logout",
          },
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        )
        const afterLogout = await processes.runUntil(
          {
            command: gatewayBin,
            args: callArgs,
            env: cliEnv,
            tag: "eval-hosted-cli-after",
          },
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        )
        assert.notEqual(afterLogout.status, 0)
        assert.ok(afterLogout.stderr.includes("nessa login"))
      } finally {
        rmSync(cliHome, { recursive: true, force: true })
      }

      const phoneBin = join(repoRoot, "target/debug/examples/hosted_phone")
      if (existsSync(phoneBin)) {
        const phoneRun = await systemProcesses().runUntil(
          {
            command: phoneBin,
            args: [gatewayUrl, "user_member"],
            env: { PATH: process.env.PATH ?? "" },
            tag: "eval-hosted-phone",
          },
          AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        )
        assert.equal(phoneRun.status, 0, `hosted_phone exited 0:\n${phoneRun.stderr}`)
        const line = phoneRun.stdout.trim().split("\n").at(-1) ?? "{}"
        const phone = JSON.parse(line) as {
          signedInBefore?: string
          signIn?: string
          signedInAfter?: string
          keychainHoldsToken?: boolean
          refreshDueInMs?: number
          principalId?: string
          refresh?: { ok?: boolean }
          signOut?: string
          openAfterSignOut?: string
        }
        assert.equal(phone.signedInBefore, "Ok(false)")
        assert.equal(phone.signIn, "Ok(())")
        assert.equal(phone.signedInAfter, "Ok(true)")
        assert.equal(phone.keychainHoldsToken, true)
        assert.ok((phone.refreshDueInMs ?? 0) > 0)
        assert.ok(phone.principalId?.startsWith("ext_principal_"))
        assert.equal(phone.refresh?.ok, true)
        assert.equal(phone.signOut, "Ok(())")
        assert.equal(phone.openAfterSignOut, "SignedOut")
      }

      const preRemovalToken = idp.token("user_member")
      idp.remove("user_member")
      await waitFor(
        async () => member.closedAt !== undefined,
        (closed) => closed,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "removed member session to close",
      )
      assert.equal(member.closedBy, "authorization_lost")
      assert.equal(admin.closedAt, undefined, "removing member does not close admin")

      const lateAnswer = await NessaClient.connect({
        stage: "ci",
        url: gatewayUrl.replace(/^http/, "ws"),
        role: "surface",
        surface: { kind: "panel", instance: "eval-hosted-removed" },
        client: { id: "eval-hosted-removed", version: "0.1.0", platform: "node" },
        profile: "product",
        auth: { credential: preRemovalToken },
      }).then(
        (client) => {
          client.close()
          return "admitted"
        },
        (error) => refusalOf(error) ?? "refused",
      )
      assert.ok(
        lateAnswer === "authentication_failed" || lateAnswer === "unauthorized",
        `removed member's old token refused with ${lateAnswer}`,
      )
    } finally {
      currentIdp = undefined
      for (const session of sessions) {
        try {
          session.client.close()
        } catch (error) {
          void error
        }
      }
    }
  },
)
