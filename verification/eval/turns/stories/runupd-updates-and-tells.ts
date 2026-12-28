import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { tmpdir } from "node:os"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { fakeProgram, statusOf } from "../../desktop/pages/agents-tab.ts"

export default story(
  {
    rule: "RUNUPD-024",
    scenario: "updates-and-tells",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const { required } = await statusOf(owner, "codex")
    assert.ok(required, "the catalog names the oldest Codex that Nessa supports")
    const program = fakeProgram("codex", "0.150.0", tmpdir(), required)
    try {
      await owner.agents.setExecutablePath(
        { agent: "codex", path: program.path },
        { requestId: randomUUID() },
      )
      const outdated = await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.state === "outdated",
        abort,
        "the pinned copy to be too old",
      )
      assert.equal(outdated.update, "possible")
      const requestId = randomUUID()
      const started = await owner.agents.updateRuntimes({ agent: "codex" }, { requestId })
      assert.deepEqual(
        started.generations.map((each) => each.agent),
        ["codex"],
      )
      const settled = await waitFor(
        () => statusOf(owner, "codex"),
        (status) => status.update !== "running" && status.state === "ready",
        abort,
        "the updated copy to be ready",
      )
      assert.equal(settled.version, required)
      assert.ok(settled.generation > started.generations[0]!.generation)
      const again = await owner.agents.updateRuntimes({ agent: "codex" }, { requestId })
      assert.deepEqual(again, started, "a retry hears the first answer")
      await assert.rejects(
        owner.agents.updateRuntimes({}, { requestId }),
        (error: { code?: string }) => error.code === "request_reused",
      )
      assert.equal(program.runs().filter((run) => run === "update").length, 1)
    } finally {
      program.remove()
    }
  },
)
