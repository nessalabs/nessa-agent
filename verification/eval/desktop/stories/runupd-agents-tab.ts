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
} from "../pages/agents-tab.ts"

const words: Record<string, string> = {
  resolving: "Looking",
  ready: "Ready",
  missing: "Not installed",
  unresolved: "Can't check",
  outdated: "Needs update",
  blocked: "Not supported",
  shadowed: "Older copy",
  invalid: "Can't use",
  managed: "Provided",
}

export default story(
  {
    rule: "RUNUPD-020",
    scenario: "one-presentation-per-state",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const program = fakeProgram("codex", "0.150.0", tmpdir())
    try {
      const { page } = await people.owner.window("chromium")
      await openAgentsTab(page, abort)
      const listed = await owner.agents.listRuntimes()
      for (const status of listed.items) {
        await settled(page, status.agent, abort)
        const shown = await waitFor(
          () => rowLabel(page, status.agent),
          (label) => label === words[status.state] || label === "Almost ready",
          abort,
          `${status.agent}'s row to say ${words[status.state]}`,
        )
        assert.ok(shown, status.agent)
      }

      await row(page, "codex").click()
      const before = await statusOf(owner, "codex")
      await typePath(page, program.temporaryPath)
      await waitFor(
        () => dialog(page).innerText(),
        (text) => text.includes("It's in a temporary folder."),
        abort,
        "the dialog to say why a file in a temporary folder is refused",
      )
      assert.equal(
        (await statusOf(owner, "codex")).pinned,
        before.pinned,
        "a refused path stores nothing",
      )

      await dialog(page).locator(".agent-runtime-path-entry input").fill(program.path)
      await dialog(page).getByRole("button", { name: "Use", exact: true }).click()
      await settled(page, "codex", abort)
      const pinned = await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.pinned && status.state === "outdated",
        abort,
        "the gateway to pin the outdated copy",
      )
      assert.equal(await rowLabel(page, "codex"), "Needs update")
      const text = await dialog(page).innerText()
      assert.ok(text.includes("Chosen by you"), text)
      assert.ok(text.includes("0.150.0"), text)
      assert.ok(text.includes(`needs ${pinned.required} or newer`), text)
      assert.equal(pinned.update, "possible")
      assert.ok(pinned.updateCommand && !text.includes(pinned.updateCommand), text)
      assert.ok(
        await dialog(page)
          .getByRole("button", { name: "Update", exact: true })
          .isEnabled(),
      )

      await dialog(page)
        .getByRole("button", { name: "Find it automatically instead" })
        .click()
      await settled(page, "codex", abort)
      const automatic = await waitFor(
        () => statusOf(owner, "codex"),
        (status) => !status.pinned,
        abort,
        "the pin to be cleared",
      )
      assert.equal(await rowLabel(page, "codex"), words[automatic.state])
    } finally {
      program.remove()
    }
  },
)
