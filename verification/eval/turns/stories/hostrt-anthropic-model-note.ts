import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  claudeWithNotes,
  lastLaunchEnvironment,
  SETTINGS_MODEL,
  startWithNotes,
} from "../readiness-notes.ts"
import { seedConversation } from "../turns.ts"

export default story(
  {
    rule: "HOSTRT-027",
    scenario: "anthropic-model-note",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "fault.loginShell"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    await startWithNotes(world)
    const client = await people.owner.app()
    const { answer, claude } = await claudeWithNotes(client, abort)
    assert.deepEqual(
      claude.notes?.find((note) => note.kind === "anthropic_model_in_settings"),
      { kind: "anthropic_model_in_settings", names: ["ANTHROPIC_MODEL"] },
    )
    assert.ok(!JSON.stringify(answer).includes(SETTINGS_MODEL), "status names no value")

    const agent = world.agent("claude")
    await seedConversation(
      client,
      (turn) => agent.queueTurn(turn),
      "claude",
      "a turn",
      abort,
    )
    assert.ok(lastLaunchEnvironment(world) !== undefined, "a note never stops the launch")
  },
)
