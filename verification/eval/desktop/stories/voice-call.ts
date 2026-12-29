import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { openVoiceChatPage } from "../pages/voice-chat.ts"
import { startVoiceCall } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const VOICE_KEY_DIALOG = '[data-voice-key="dialog"]'
const VOICE_DOCK = ".voice-dock"
const VOICE_TAB = `${FOCUSED_PANE} .voice-tab`
const VOICE_GLOW = ".workspace-dock .voice-glow"
const VOICE_ROW = '[data-setting="voice"]'

export default story(
  {
    rule: "VOICECALL-001",
    scenario: "voice-call-key-dialog-listening-mute-pause-resume-and-end",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    const scripted = await openVoiceChatPage(baseWindow.page, {
      now: () => world.clock.wallNow(),
      keySaved: false,
      handle: (method, params) => {
        if (method === "voice.setKey")
          assert.ok(typeof params.key === "string" && params.key.length > 0)
        return undefined
      },
    })
    const { calls, heard } = scripted

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before voice call flow",
      )

      await scripted.openChat(abort)

      const pane = page.locator(FOCUSED_PANE)
      const more = pane.locator(".desktop-composer-more")
      await waitFor(
        () => more.count(),
        (count) => count === 1,
        abort,
        "+ to render in composer",
      )

      await startVoiceCall(page, pane)
      const keyDialog = page.locator(VOICE_KEY_DIALOG)
      await waitFor(
        () => keyDialog.count(),
        (count) => count === 1,
        abort,
        "voice key dialog to appear when no key is saved",
      )
      assert.equal(calls.length, 0)
      assert.equal(await page.locator(VOICE_DOCK).count(), 0)

      await keyDialog.locator('[data-voice-key="input"]').fill("sk-eval-voice-key-1234")
      await keyDialog.locator('[data-voice-key="save"]').click()
      await waitFor(
        () => keyDialog.count(),
        (count) => count === 0,
        abort,
        "voice key dialog to close after saving",
      )

      await waitFor(
        async () =>
          (await page.locator(VOICE_DOCK).count()) === 1
            ? page.locator(VOICE_DOCK).getAttribute("data-phase")
            : null,
        (phase) => phase === "listening",
        abort,
        "voice call to enter listening phase after saving key",
      )
      assert.equal(calls.length, 1)
      assert.equal(await page.locator(VOICE_GLOW).count(), 1)

      const tab = page.locator(VOICE_TAB)
      for (const name of ["Mute voice", "Mute microphone", "Pause call", "End call"]) {
        assert.equal(
          await tab.getByRole("button", { name, exact: true }).isVisible(),
          true,
          `expected ${name} button to be visible on voice tab`,
        )
      }

      const clearsBefore = heard.filter(
        (event) => event.type === "input_audio_buffer.clear",
      ).length
      await tab.getByRole("button", { name: "Mute microphone", exact: true }).click()
      await waitFor(
        () => heard.filter((event) => event.type === "input_audio_buffer.clear").length,
        (count) => count === clearsBefore + 1,
        abort,
        "muting microphone to clear input audio buffer",
      )
      await tab.getByRole("button", { name: "Unmute microphone", exact: true }).click()
      await waitFor(
        async () => (await tab.textContent()) ?? "",
        (text) => text.includes("Listening"),
        abort,
        "unmuting microphone to return to Listening",
      )

      await tab.getByRole("button", { name: "Pause call", exact: true }).click()
      await waitFor(
        async () =>
          (await page.locator(VOICE_DOCK).count()) === 1
            ? page.locator(VOICE_DOCK).getAttribute("data-phase")
            : null,
        (phase) => phase === "paused",
        abort,
        "Pause call to transition voice dock to paused",
      )
      await tab.getByRole("button", { name: "Resume call", exact: true }).click()
      await waitFor(
        async () =>
          calls.length === 2 &&
          (await page.locator(VOICE_DOCK).count()) === 1 &&
          (await page.locator(VOICE_DOCK).getAttribute("data-phase")) === "listening",
        (resumed) => resumed,
        abort,
        "Resume call to mint a new call and return to listening",
      )

      await tab.getByRole("button", { name: "End call", exact: true }).click()
      await waitFor(
        () => page.locator(VOICE_DOCK).count(),
        (count) => count === 0,
        abort,
        "End call to close voice dock",
      )
      await more.click()
      const again = page.getByRole("menuitem", { name: "Start a voice call" })
      await again.waitFor()
      assert.equal(await again.getAttribute("aria-disabled"), null)
      await page.keyboard.press("Escape")
      await again.waitFor({ state: "detached" })

      await openSettings(page, abort, "Accounts")
      await waitFor(
        () => page.locator(`${VOICE_ROW}[data-voice-key="saved"]`).count(),
        (count) => count === 1,
        abort,
        "Accounts voice row to report saved key",
      )
      assert.equal(await page.locator(`${VOICE_ROW} input`).count(), 0)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
