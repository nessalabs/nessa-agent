import assert from "node:assert/strict"
import { tmpdir } from "node:os"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  dialog,
  fakeProgram,
  openAgentsTab,
  row,
  rowLabel,
  settled,
  statusOf,
  typePath,
  updateFrom,
} from "../pages/agents-tab.ts"

export default story(
  {
    rule: "RUNUPD-026",
    scenario: "updates-from-the-window",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const required = (await statusOf(owner, "codex")).required
    assert.ok(required, "the catalog names the oldest Codex that Nessa supports")
    const program = fakeProgram("codex", "0.150.0", tmpdir(), required)
    try {
      const { page } = await people.owner.window("chromium")
      await openAgentsTab(page, abort)
      await row(page, "codex").click()
      await typePath(page, program.path)
      await settled(page, "codex", abort)
      await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.pinned && status.state === "outdated",
        abort,
        "the outdated copy to be pinned",
      )
      await dialog(page).getByRole("button", { name: "Done" }).click()
      const said = page.evaluate(
        () =>
          new Promise<string[]>((resolve) => {
            const words: string[] = []
            const read = () => {
              const label = document
                .querySelector('[data-agent-runtime="codex"] .agent-runtime-words + *')
                ?.textContent?.trim()
              if (label && label !== words.at(-1)) words.push(label)
              if (words.includes("Updating") && label === "Ready") resolve(words)
              else requestAnimationFrame(read)
            }
            read()
          }),
      )
      await updateFrom(page, "Update")
      assert.deepEqual(await said, ["Needs update", "Updating", "Ready"])
      assert.equal(await rowLabel(page, "codex"), "Ready")
      const updated = await statusOf(owner, "codex")
      assert.equal(updated.state, "ready")
      assert.equal(updated.version, required)
      assert.equal(program.runs().filter((run) => run === "update").length, 1)

      const generation = updated.generation
      await updateFrom(page, "Refresh")
      await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.generation > generation && status.state === "ready",
        abort,
        "Refresh to look at the program again",
      )
      assert.equal(program.runs().filter((run) => run === "update").length, 1)
    } finally {
      program.remove()
    }
  },
)
