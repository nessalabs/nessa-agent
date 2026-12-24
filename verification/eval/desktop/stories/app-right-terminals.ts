import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { appWorld, installedApp, journaled } from "../apps.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "APPRIGHT-017",
    scenario: "plugin-runs-command",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { app: none } = await installedApp(world, owner, "none", ["sessions.change"])
    const { app: reader } = await installedApp(world, owner, "reader", [
      "terminals.read.everywhere",
    ])
    const { app: runner, principal } = await installedApp(world, owner, "runner", [
      "terminals.change.everywhere",
    ])
    const open = () => ({ cols: 80, rows: 24 })
    const type = (text: string) => Buffer.from(text).toString("base64")
    try {
      assert.equal(await refusal(none.window.listTerminals()), "not_allowed")
      assert.equal(await refusal(reader.window.openTerminal(open())), "not_allowed")

      const { terminal } = await runner.window.openTerminal(open())
      const { terminalId } = terminal
      await runner.window.writeTerminal({
        terminalId,
        data: type("seq 1 700; echo plugin-$((6 * 7))\r"),
      })
      const read = await waitFor(
        () => reader.window.getTerminalText({ terminalId, count: 20 }),
        ({ lines }) => lines.includes("plugin-42"),
        abort,
        "the command's output as text",
      )
      const again = await reader.window.getTerminalText({
        terminalId,
        start: read.start + read.lines.indexOf("plugin-42"),
        count: 1,
      })
      assert.deepEqual(again.lines, ["plugin-42"])
      const long = await reader.window.getTerminalText({ terminalId, count: 500 })
      assert.ok(long.lines.includes("300") && long.lines.includes("700"))
      assert.equal(
        await refusal(
          reader.window.writeTerminal({ terminalId, data: type("typed-by-reader\r") }),
        ),
        "not_allowed",
      )
      const after = await reader.window.getTerminalText({ terminalId, count: 100 })
      assert.ok(!after.lines.some((line) => line.includes("typed-by-reader")))

      const { items: seen } = await owner.window.listTerminals()
      assert.deepEqual(
        seen.map((each) => each.terminalId),
        [terminalId],
        "the person sees the plugin's terminal",
      )
      await runner.window.closeTerminal({ terminalId })
      assert.deepEqual((await owner.window.listTerminals()).items, [])
      assert.equal(
        await refusal(reader.window.getTerminalText({ terminalId, count: 1 })),
        "terminal_not_found",
      )

      const kept = await journaled(world, principal, "allowed")
      assert.deepEqual(
        kept.map((record) => record.method),
        ["terminals.open", "terminals.open", "terminals.write", "terminals.close"],
      )
      assert.equal((kept[1]?.app as { readonly target?: string }).target, terminalId)
      assert.ok(!JSON.stringify(kept).includes("echo"), "what was typed is not kept")
    } finally {
      none.close()
      reader.close()
      runner.close()
    }
  },
)
