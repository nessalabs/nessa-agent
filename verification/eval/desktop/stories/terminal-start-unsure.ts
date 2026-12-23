import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openWindowOnRefusedTerminals, toastWords } from "../pages/refused-terminal.ts"

const NAME = "Started after all"

const started = {
  terminalId: `t_${"4".repeat(32)}`,
  channelId: null,
  title: NAME,
  kind: "shell",
  requestId: "req-start-unsure",
  folder: "/tmp/start-unsure",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1_700_000_000_000,
  state: "running",
}

export default story(
  {
    rule: "DESKAREA-006",
    scenario: "terminal-that-may-have-started-is-shown-not-started-again",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    let openAttempts = 0
    const { scripted, toast } = await openWindowOnRefusedTerminals(
      baseWindow.page,
      {
        now: () => world.clock.wallNow(),
        handle: (method, _params, _socket, emitEvent) => {
          if (method === "terminal.list") return { ok: true, payload: { terminals: [] } }
          if (method !== "terminal.open") return undefined
          openAttempts += 1
          emitEvent("terminal.listed", { terminals: [started] })
          return {
            ok: false,
            error: {
              code: "terminal_start_failed",
              message: "The shell did not answer",
              applied: "unknown",
            },
          }
        },
      },
      abort,
    )

    try {
      const { page } = scripted
      await page.keyboard.press("ControlOrMeta+KeyJ")
      await waitFor(
        () => toast.count(),
        (count) => count === 1,
        abort,
        "a start without an answer to raise a failure toast",
      )
      assert.deepEqual(await toastWords(page), {
        title: "Couldn’t open a terminal",
        body: "The shell may have started. Check your terminals before you try again.",
      })
      assert.equal(await toast.getByRole("button", { name: "Try again" }).count(), 0)

      await toast.getByRole("button", { name: "Show terminals" }).click()
      await waitFor(
        () => page.getByText(NAME, { exact: true }).count(),
        (count) => count > 0,
        abort,
        "the terminal that started to be listed",
      )
      assert.equal(openAttempts, 1)
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
