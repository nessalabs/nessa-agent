import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  claudeWithNotes,
  lastLaunchEnvironment,
  SHELL_SECRET,
  startWithNotes,
} from "../readiness-notes.ts"
import { seedConversation } from "../turns.ts"

export default story(
  {
    rule: "HOSTRT-030",
    scenario: "shell-only-credentials-note",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "fault.loginShell"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    await startWithNotes(world)
    const client = await people.owner.app()
    const { answer, claude } = await claudeWithNotes(client, abort)
    assert.deepEqual(
      claude.notes?.find((note) => note.kind === "provider_credentials_in_shell"),
      { kind: "provider_credentials_in_shell", names: ["AWS_ACCESS_KEY_ID"] },
    )
    assert.ok(!JSON.stringify(answer).includes(SHELL_SECRET), "status names no value")
    for (const other of answer.agents.filter((each) => each.agent !== "claude"))
      assert.equal(
        other.notes,
        undefined,
        `${other.agent} is not told about claude's keys`,
      )

    const agent = world.agent("claude")
    await seedConversation(
      client,
      (turn) => agent.queueTurn(turn),
      "claude",
      "a turn",
      abort,
    )
    const environment = lastLaunchEnvironment(world)
    assert.ok(environment !== undefined, "the claude adapter recorded its launch")
    assert.ok(
      !environment.includes("AWS_ACCESS_KEY_ID"),
      "a shell-only credential is not passed on",
    )
  },
)
