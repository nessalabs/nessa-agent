import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const GITHUB_ROW = '[data-setting="github"]'
const GITHUB_AVATAR = '[data-setting="github"] [data-slot="contact-avatar"] img'
const GITHUB_STATUS = ".settings-github-status"
const GITHUB_ACTIONS = ".settings-github-actions"

const FAKE_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+X2ZkAAAAASUVORK5CYII=",
  "base64",
)

export default story(
  {
    rule: "GHACCT-001",
    scenario: "github-account-connect-hover-and-disconnect",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    let state: "signed_out" | "connecting" | "connected" = "signed_out"
    const deviceCode = "EVAL-7742"
    const verificationUri = "https://github.com/login/device"
    const installUrl = "https://github.com/apps/nessa-eval/installations/new"
    const avatarRequests: string[] = []

    const connectionPayload = () => {
      if (state === "signed_out") return { state: "signed_out", installUrl }
      if (state === "connecting") {
        return {
          state: "connecting",
          code: {
            userCode: deviceCode,
            verificationUri,
            expiresInSeconds: 600,
          },
          installUrl,
        }
      }
      return {
        state: "connected",
        account: { id: 424242, login: "nessa-eval-user" },
        installUrl,
      }
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
        "github.status",
        "github.connect",
        "github.disconnect",
        "vault.status",
      ],
      handle: (method) => {
        if (method === "github.status") {
          return { ok: true, payload: connectionPayload() }
        }
        if (method === "github.connect") {
          state = "connecting"
          return { ok: true, payload: connectionPayload() }
        }
        if (method === "github.disconnect") {
          state = "signed_out"
          return { ok: true, payload: connectionPayload() }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await page.route("https://avatars.githubusercontent.com/**", (route) => {
        avatarRequests.push(route.request().url())
        return route.fulfill({ contentType: "image/png", body: FAKE_PNG })
      })

      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before opening Accounts",
      )
      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings dialog to open",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
      await page.locator(SETTINGS_TAB, { hasText: "Accounts" }).click()

      const row = page.locator(GITHUB_ROW)
      await waitFor(
        async () =>
          (await row.count()) > 0 ? row.getAttribute("data-github-state") : null,
        (val) => val === "signed-out",
        abort,
        "GitHub row to start signed-out",
      )

      await row.getByRole("button", { name: "Connect…", exact: true }).click()
      await waitFor(
        async () => {
          const code = row.locator("[data-github-code]")
          if ((await code.count()) === 0) return null
          return code.getAttribute("data-github-code")
        },
        (shown) => shown === deviceCode,
        abort,
        "GitHub device code to appear while connecting",
      )
      assert.equal(
        await row.locator("[data-github-open]").getAttribute("href"),
        verificationUri,
      )

      state = "connected"
      await waitFor(
        async () =>
          (await row.count()) > 0 ? row.getAttribute("data-github-state") : null,
        (val) => val === "connected",
        abort,
        "GitHub row to transition to connected",
      )
      assert.ok(((await row.textContent()) ?? "").includes("@nessa-eval-user"))
      assert.equal(await row.locator(GITHUB_STATUS).textContent(), "Connected")

      await waitFor(
        async () => {
          const img = page.locator(GITHUB_AVATAR)
          if ((await img.count()) === 0) return false
          return img.evaluate(
            (el) =>
              (el as HTMLImageElement).complete &&
              (el as HTMLImageElement).naturalWidth > 0,
          )
        },
        (loaded) => loaded,
        abort,
        "GitHub avatar image to load",
      )
      assert.ok(
        avatarRequests.some((url) => url.includes("/u/424242")),
        `expected avatar request for account id 424242, saw ${JSON.stringify(avatarRequests)}`,
      )

      await page.mouse.move(1, 1)
      await waitFor(
        async () => {
          const actions = row.locator(GITHUB_ACTIONS)
          if ((await actions.count()) === 0) return null
          return actions.evaluate((el) => getComputedStyle(el).opacity)
        },
        (opacity) => opacity === "0",
        abort,
        "GitHub actions to hide at rest",
      )

      await row.hover()
      await waitFor(
        async () => {
          const actions = row.locator(GITHUB_ACTIONS)
          if ((await actions.count()) === 0) return null
          return actions.evaluate((el) => getComputedStyle(el).opacity)
        },
        (opacity) => opacity === "1",
        abort,
        "GitHub actions to reveal on hover",
      )
      assert.equal(
        await row.locator("[data-github-repositories]").getAttribute("href"),
        installUrl,
      )

      await row.getByRole("button", { name: "Disconnect", exact: true }).click()
      await waitFor(
        async () =>
          (await row.count()) > 0 ? row.getAttribute("data-github-state") : null,
        (val) => val === "signed-out",
        abort,
        "GitHub row to return to signed-out on Disconnect",
      )

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
