import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openWindowOnRefusedTerminals, toastWords } from "../pages/refused-terminal.ts"

const refused = {
  ok: false,
  error: { code: "terminal_unavailable", message: "Terminals are not available" },
} as const

export default story(
  {
    rule: "TERM-002",
    scenario: "terminal-open-unavailable-raises-toast-and-logs-nothing",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    let openAttempts = 0
    const { scripted, toast, consoleWarnings } = await openWindowOnRefusedTerminals(
      baseWindow.page,
      {
        now: () => world.clock.wallNow(),
        handle: (method) => {
          if (method === "terminal.open") openAttempts += 1
          return method === "terminal.list" || method === "terminal.open"
            ? refused
            : undefined
        },
      },
      abort,
    )

    try {
      const { page } = scripted
      assert.equal(await toast.count(), 0)

      await page.keyboard.press("ControlOrMeta+KeyJ")
      await waitFor(
        () => toast.count(),
        (count) => count === 1,
        abort,
        "ControlOrMeta+KeyJ against a gateway without terminals to raise a failure toast",
      )
      assert.equal(openAttempts, 1)
      assert.deepEqual(await toastWords(page), {
        title: "Couldn’t open a terminal",
        body: "Terminals aren't available on this computer.",
      })

      await page.keyboard.press("ControlOrMeta+KeyJ")
      await waitFor(
        () => toast.innerText(),
        (text) => /×2/.test(text),
        abort,
        "a repeated unavailable failure to fold into one toast",
      )
      assert.equal(await toast.count(), 1)
      assert.equal(openAttempts, 2)

      assert.deepEqual(consoleWarnings, [])
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
