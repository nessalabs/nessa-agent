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
} from "../pages/agents-tab.ts"

export default story(
  {
    rule: "RUNUPD-020",
    scenario: "system-picker-chooses-the-program",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const program = fakeProgram("codex", "0.150.0", tmpdir())
    try {
      const window = await people.owner.window("chromium", {
        host: "desktop",
        userAgent:
          "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
      })
      const host = window.host
      assert.ok(host, "the desktop window exposes the faked host")
      const page = window.page
      await openAgentsTab(page, abort)
      await row(page, "codex").click()
      const before = await statusOf(owner, "codex")

      await host.queuePicks({ programs: [null] })
      await dialog(page)
        .getByRole("button", { name: /Choose (the file|another copy…)/ })
        .click()
      await waitFor(
        async () => (await host.asked()).picked,
        (picked) => picked.includes("program"),
        abort,
        "the system's picker to be asked",
      )
      assert.equal(
        await dialog(page).locator("input").count(),
        0,
        "a cancelled pick types nothing",
      )
      assert.equal((await statusOf(owner, "codex")).pinned, before.pinned)

      await host.queuePicks({ programs: [program.path] })
      await dialog(page)
        .getByRole("button", { name: /Choose (the file|another copy…)/ })
        .click()
      await settled(page, "codex", abort)
      await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.pinned && status.path === program.path,
        abort,
        "the gateway to pin the picked program",
      )
      await waitFor(
        () => rowLabel(page, "codex"),
        (label) => label === "Needs update",
        abort,
        "the row to show the picked program's status",
      )
      assert.equal(
        (await host.asked()).picked.filter((each) => each === "program").length,
        2,
      )

      await dialog(page)
        .getByRole("button", { name: "Find it automatically instead" })
        .click()
      await settled(page, "codex", abort)
    } finally {
      program.remove()
    }
  },
)
