import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { newChat, sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'
const LINK = "https://github.com/nessalabs/nessa-agent/pull/2430"

export default story(
  {
    rule: "COMPPILL-001",
    scenario: "pills-sent-as-their-words",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })

    const chatId = randomUUID()
    const title = "Composer pills chat"
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["pills ready"] }, { do: "end" }],
    })
    await newChat(client, { sessionId: chatId, agent: agent.kind })
    await sendText(client, chatId, "seed pills")
    const settled = await waitFor(
      () => client.sessions.get({ sessionId: chatId }),
      (view) => view.messages.some((message) => message.status === "completed"),
      abort,
      "seeded chat to settle",
    )
    await client.sessions.rename({ sessionId: chatId, title })
    const seen = new Set(settled.messages.map((message) => message.turnId))

    const page = await hostWindow.page.context().newPage()
    try {
      await page.setViewportSize({ width: 420, height: 760 })
      await page.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential: readFileSync(served.appTokenFile, "utf8").trim(),
        panel: true,
      })
      await page.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      await page.locator('[data-slot="chat-tabs-messages"]').first().click()
      await page
        .locator("[data-slot=conversation-history-item]")
        .filter({ hasText: title })
        .first()
        .click()

      const composer = page.locator(COMPOSER)
      await composer.click()
      const pills = () => composer.locator("[data-chip-id]").allTextContents()
      const pilled = (labels: string[], what: string) =>
        waitFor(
          pills,
          (shown) => JSON.stringify(shown) === JSON.stringify(labels),
          abort,
          what,
        )

      await page.keyboard.type("/code-review @src/__init__.py against ")
      await pilled(
        ["code-review", "__init__.py"],
        "a typed skill and file to become pills",
      )
      await composer.evaluate((field, text) => {
        const clipboardData = new DataTransfer()
        clipboardData.setData("text/plain", text)
        field.dispatchEvent(
          new ClipboardEvent("paste", {
            clipboardData,
            bubbles: true,
            cancelable: true,
          }),
        )
      }, `${LINK} @pkg/__init__.py`)
      await pilled(
        ["code-review", "__init__.py", "nessa-agent #2430", "__init__.py"],
        "a pasted link and file to become pills",
      )
      const all = await pills()
      await page.locator("#chat-tab-c0").evaluate((tab: HTMLElement) => tab.click())
      await waitFor(pills, (shown) => shown.length === 0, abort, "the other tab's draft")
      await page.locator("#chat-tab-c1").evaluate((tab: HTMLElement) => tab.click())
      await pilled(all, "the draft's pills to come back with its tab")
      await composer.click()
      await page.keyboard.press("ControlOrMeta+End")
      for (let step = 0; step < 3; step++) await page.keyboard.press("ArrowLeft")
      await page.keyboard.type("PR ")
      await page.keyboard.press("ControlOrMeta+End")
      await page.keyboard.type(" if a < b")
      assert.equal((await pills()).length, 4, "typing beside a pill keeps it")

      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["got: ${prompt.text}"] }, { do: "end" }],
      })
      await page.keyboard.press("Enter")

      const sent = `/code-review @src/__init__.py against PR ${LINK} @pkg/__init__.py if a < b`
      const answered = await waitFor(
        () => client.sessions.get({ sessionId: chatId }),
        (view) =>
          view.messages.some(
            (message) => !seen.has(message.turnId) && message.status === "completed",
          ),
        abort,
        "message with pills to be answered",
      )
      const said = answered.messages
        .filter((message) => !seen.has(message.turnId))
        .flatMap((message) => message.parts ?? [])
        .map((part) => part.text ?? "")
        .join("")
      assert.ok(said.includes(`got: ${sent}`), `the agent received: ${said}`)
      await pilled([], "composer to clear after Send")
    } finally {
      await page.close()
    }
  },
)
