import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import { STARTING, gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { sendAndExpectReply } from "../pages/workspace.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const CONNECTING_SPLASH = "[data-nessa-connecting]"
const STARTUP_SCREEN = "[data-nessa-startup-screen]"
const VAULT_DIALOG = "[data-vault-dialog]"

async function assertConnectingSplashCoversWindow(
  page: Page,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    () => page.locator(CONNECTING_SPLASH).count(),
    (count) => count > 0,
    abort,
    "connecting splash to appear while gateway is starting",
  )
  const look = await page.evaluate(
    ([splashSelector, vaultSelector]) => {
      const splash = document.querySelector(splashSelector)
      const centre = document.elementFromPoint(innerWidth / 2, innerHeight / 2)
      const corner = document.elementFromPoint(innerWidth - 4, innerHeight - 4)
      return {
        on: Boolean(
          splash &&
          centre &&
          splash.contains(centre) &&
          corner &&
          splash.contains(corner),
        ),
        word: splash?.textContent?.trim() ?? "",
        vault: document.querySelectorAll(vaultSelector).length,
        empty: Array.from(document.querySelectorAll("body *")).some((node) => {
          if (node.childElementCount !== 0) return false
          if (node.textContent?.trim() !== "No chats yet") return false
          if (splash?.contains(node)) return false
          const box = node.getBoundingClientRect()
          const top = document.elementFromPoint(
            box.x + box.width / 2,
            box.y + box.height / 2,
          )
          return Boolean(top && node.contains(top))
        }),
      }
    },
    [CONNECTING_SPLASH, VAULT_DIALOG],
  )
  assert.equal(look.on, true, "connecting splash must cover window centre and corner")
  assert.ok(
    look.word.includes("Connecting"),
    `connecting splash should say Connecting, got ${JSON.stringify(look.word)}`,
  )
  assert.equal(look.empty, false, "empty workspace must not show through splash")
  assert.equal(look.vault, 0, "vault unlock dialog must not open before gateway is up")
}

export default story(
  {
    rule: "GWLAUNCH-001",
    scenario: "desktop-window-launch-and-slow-launch-while-gateway-starts",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    const conversationId = randomUUID()
    const initialReply = "launch seed reply"
    await agent.queueTurn({
      steps: [{ do: "text", chunks: [initialReply] }, { do: "end" }],
    })
    await newChat(client, { sessionId: conversationId, agent: agent.kind })
    await sendText(client, conversationId, "launch seed prompt")
    await waitFor(
      async () => {
        const view = await client.sessions.get({ sessionId: conversationId })
        return view.messages.some((message) => message.status === "completed")
      },
      (done) => done,
      abort,
      "initial seeded conversation turn to settle",
    )

    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for launch check")

    const context = await browser.newContext({ viewport: { width: 1280, height: 800 } })
    const pageErrors: string[] = []
    try {
      await context.addInitScript(gatewayHost, {
        endpoint,
        credential,
        starting: STARTING,
      })
      const page = await context.newPage()
      page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
      page.on("console", (message) => {
        if (message.type() === "error")
          pageErrors.push(`console.error: ${message.text()}`)
      })
      await page.goto(`${origin}/desktop.html`)
      const row = chatRow(page, conversationId).first()
      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        "seeded conversation row to list on initial load",
      )

      const removeKey = () =>
        page.evaluate((key) => sessionStorage.removeItem(key), STARTING.key)

      await page.evaluate((key) => sessionStorage.setItem(key, "1"), STARTING.key)
      try {
        await page.reload()
        await assertConnectingSplashCoversWindow(page, abort)
        await waitFor(
          () =>
            page.evaluate(
              () =>
                (
                  window as unknown as {
                    __fakeHostAsked?: { load_gateway_endpoint?: number }
                  }
                ).__fakeHostAsked?.load_gateway_endpoint ?? 0,
            ),
          (asked) => asked > 0,
          abort,
          "window to request gateway endpoint while starting",
        )
        assert.equal(
          await page.locator(STARTUP_SCREEN).count(),
          0,
          "startup screen must not appear while gateway is starting",
        )
      } finally {
        await removeKey().catch(() => removeKey().catch(() => undefined))
      }

      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        "main conversation to list once gateway is up",
      )
      await waitFor(
        () => page.locator(CONNECTING_SPLASH).count(),
        (count) => count === 0,
        abort,
        "connecting splash to detach after listing",
      )
      assert.equal(
        await page.locator(STARTUP_SCREEN).count(),
        0,
        "startup screen must not cover window after gateway is up",
      )

      await page.evaluate(({ key, hold }) => sessionStorage.setItem(key, String(hold)), {
        key: STARTING.key,
        hold: 1_000,
      })
      try {
        await page.reload()
        await waitFor(
          () =>
            page.evaluate(
              () =>
                (window as unknown as { __fakeHostStillStarting?: number })
                  .__fakeHostStillStarting ?? 0,
            ),
          (count) => count > 0,
          abort,
          "slow launch to outlast host hold and return still-starting",
        )
        assert.equal(
          await page.locator(STARTUP_SCREEN).count(),
          0,
          "startup screen must not appear for still-starting refusal",
        )
        assert.ok(
          (await page.locator(CONNECTING_SPLASH).count()) > 0,
          "connecting splash must remain visible while host reports still-starting",
        )
      } finally {
        await removeKey().catch(() => removeKey().catch(() => undefined))
      }

      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        "main conversation to list after slow launch",
      )
      assert.equal(
        await page.locator(STARTUP_SCREEN).count(),
        0,
        "startup screen must not cover window after slow launch recovers",
      )

      await row.click()
      await sendAndExpectReply(
        page,
        agent,
        "follow-up after gateway launch",
        "launch recovery reply",
        abort,
      )
      assert.deepEqual(pageErrors, [], `unexpected page errors: ${pageErrors.join("; ")}`)
    } finally {
      await context.close()
    }
    assert.deepEqual(baseWindow.errors(), [])
  },
)
