import assert from "node:assert/strict"
import { tmpdir } from "node:os"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  dialog,
  fakeProgram,
  openAgentsTab,
  row,
  settled,
  statusOf,
  typePath,
} from "../pages/agents-tab.ts"

export default story(
  {
    rule: "RUNUPD-022",
    scenario: "copy-never-runs",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const program = fakeProgram("codex", "0.150.0", tmpdir())
    try {
      const { page } = await people.owner.window("chromium")
      await page.evaluate(() => {
        const copied: string[] = []
        Object.assign(window, { copied })
        Object.defineProperty(navigator, "clipboard", {
          configurable: true,
          value: { writeText: async (text: string) => void copied.push(text) },
        })
      })
      await openAgentsTab(page, abort)
      await row(page, "codex").click()
      await typePath(page, program.path)
      await settled(page, "codex", abort)
      const outdated = await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.pinned && status.state === "outdated",
        abort,
        "the outdated copy to be pinned",
      )
      const runs = program.runs()
      await dialog(page).getByRole("button", { name: "Copy command" }).click()
      const copied = await page.evaluate(
        () => (window as unknown as { copied: string[] }).copied,
      )
      assert.deepEqual(copied, [outdated.updateCommand])
      await new Promise((resolve) => setTimeout(resolve, 500))
      assert.deepEqual(program.runs(), runs, "copying ran nothing")
      for (const run of program.runs())
        assert.equal(run, "--version", "only versions were read")
      await dialog(page)
        .getByRole("button", { name: "Find it automatically instead" })
        .click()
      await settled(page, "codex", abort)
    } finally {
      program.remove()
    }
  },
)
