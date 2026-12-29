import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openVoiceChatPage } from "../pages/voice-chat.ts"
import { startVoiceCall } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const FRONT_ADDRESS = '[role="combobox"][aria-label="Web address"]'

export default story(
  {
    rule: "VOICECALL-003",
    scenario: "voice-opens-a-tab-shows-a-setting-and-closes-itself",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const base = await people.owner.window("chromium", { host: "desktop" })
    const sent: unknown[] = []
    const stopped: unknown[] = []
    const voice = await openVoiceChatPage(base.page, {
      now: () => world.clock.wallNow(),
      keySaved: true,
      prepare: async (page) => {
        await page.addInitScript(() =>
          localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
        )
      },
      handle: (method, params) => {
        if (method === "sessions.send") sent.push(params)
        if (method === "turns.stop") stopped.push(params)
        return undefined
      },
    })
    try {
      const { page } = voice
      const tabs = page.locator(".project-tabs [role=tab]")
      const outputs = (count: number, what: string) =>
        waitFor(
          async () => voice.outputs(),
          (answers) => answers.length === count,
          abort,
          what,
        )
      await page.locator(".issues-side .issues-side-new").click()
      await page.locator(".project-new-tab-tile").filter({ hasText: "Chats" }).click()
      await page.getByText("Voice eval chat", { exact: true }).last().click()
      await startVoiceCall(page, page.locator(FOCUSED_PANE))
      await waitFor(
        async () => voice.openCalls(),
        (open) => open === 1,
        abort,
        "the call to open",
      )
      assert.equal(voice.calls[0]?.windowTools, true)
      const dock = page.locator(".voice-dock")
      await waitFor(
        async () => ((await dock.count()) ? dock.getAttribute("data-phase") : null),
        (phase) => phase === "listening",
        abort,
        "the voice to listen",
      )

      voice.says("Where do I change the theme?", {
        name: "open_place",
        given: { place: "settings", about: "theme" },
      })
      assert.deepEqual(await outputs(1, "Settings to be opened"), ["opened"])
      await waitFor(
        async () =>
          (await page.locator(".settings-title").count())
            ? page.locator(".settings-title").first().textContent()
            : null,
        (title) => title === "Appearance",
        abort,
        "Settings to show the theme's page",
      )

      voice.says("Open a new browser tab.", { name: "open_browser_tab" })
      await outputs(2, "a tab to be opened")
      await waitFor(
        () => page.locator(".settings").count(),
        (count) => count === 0,
        abort,
        "Settings to make way for the tab",
      )
      const address = page.locator(FRONT_ADDRESS).first()
      await waitFor(
        async () => (await address.count()) && (await address.isVisible()),
        (shown) => shown === true,
        abort,
        "an empty browser tab to be in front",
      )
      voice.says("Open example dot com.", {
        name: "open_browser_tab",
        given: { address: "example.com" },
      })
      assert.deepEqual(await outputs(3, "the page to be opened"), Array(3).fill("opened"))
      assert.deepEqual(
        await tabs.evaluateAll((all) =>
          all.map((tab) => [
            tab.textContent?.trim(),
            tab.getAttribute("aria-selected") === "true",
          ]),
        ),
        [
          ["Chats", false],
          ["Browser", false],
          ["example.com", true],
        ],
        "each page is a tab of its own, the last one in front",
      )
      assert.equal(voice.openCalls(), 1, "opening pages keeps the call")

      voice.says("Close yourself.", { name: "end_call" })
      await waitFor(
        async () => voice.openCalls(),
        (open) => open === 0,
        abort,
        "the voice to hang up",
      )
      assert.equal(voice.outputs().length, 3)
      await tabs.filter({ hasText: "Chats" }).click()
      await page.locator(FOCUSED_PANE).locator(".desktop-composer-more").click()
      const again = page.getByRole("menuitem", { name: "Start a voice call" })
      await again.waitFor()
      await page.keyboard.press("Escape")
      await again.waitFor({ state: "detached" })
      assert.equal(await dock.count(), 0)
      assert.deepEqual([sent, stopped], [[], []])
      assert.deepEqual(voice.pageErrors, [])
      assert.deepEqual(voice.consoleErrors, [])
    } finally {
      await voice.close()
    }
    assert.deepEqual(base.errors(), [])
  },
)
