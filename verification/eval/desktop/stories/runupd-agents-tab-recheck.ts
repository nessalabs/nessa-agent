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
    rule: "RUNUPD-021",
    scenario: "checking-until-generation",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const program = fakeProgram("codex", "0.150.0", tmpdir())
    try {
      const { page } = await people.owner.window("chromium")
      await openAgentsTab(page, abort)
      await row(page, "codex").click()
      await typePath(page, program.path)
      await settled(page, "codex", abort)
      const before = await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.pinned,
        abort,
        "the pin",
      )
      const checks = program.runs().length
      await dialog(page).getByRole("button", { name: "Check again" }).click()
      await settled(page, "codex", abort)
      const shown = Number(await row(page, "codex").getAttribute("data-generation"))
      const after = await statusOf(owner, "codex")
      assert.ok(shown > before.generation, `shown ${shown} after ${before.generation}`)
      assert.ok(shown <= after.generation)
      await waitFor(
        () => row(page, "codex").getAttribute("data-state"),
        (state) => state !== null && state !== "resolving",
        abort,
        "the row to show a settled status",
      )
      assert.ok(program.runs().length > checks, "Check again probed the program again")
      await dialog(page)
        .getByRole("button", { name: "Find it automatically instead" })
        .click()
      await settled(page, "codex", abort)
    } finally {
      program.remove()
    }
  },
)
