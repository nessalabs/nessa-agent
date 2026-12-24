import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { seedConversation } from "../turns.ts"

function record(value: unknown): Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {}
}

export default story(
  {
    rule: "HOSTRT-028",
    scenario: "hooks-on-at-first-start",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const lastSessionOptions = async () => {
      const opened = (await claude.frames())
        .map((each) => record(each.frame))
        .findLast((frame) => frame.method === "session/new")
      assert.ok(opened !== undefined, "the adapter was asked for a session")
      return record(record(record(record(opened.params)._meta).claudeCode).options)
    }

    const listed = await client.calls.agents.list()
    assert.equal(listed.nativeHooks.claude, "on", "a first start lists Claude's hooks on")
    assert.equal(listed.nativeHooks.codex, "on", "a first start lists Codex's hooks on")

    await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "first",
      abort,
    )
    const first = await lastSessionOptions()
    assert.deepEqual(first.settingSources, ["user", "project", "local"])
    assert.equal(record(first.settings).disableAllHooks, undefined)

    await client.calls.agents.setNativeHooks(
      { agent: "claude", enabled: false },
      { requestId: "eval-native-hooks-off" },
    )
    await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "off",
      abort,
    )
    const off = await lastSessionOptions()
    assert.deepEqual(off.settingSources, [], "with hooks off no settings source loads")
    assert.equal(record(off.settings).disableAllHooks, true)
  },
)
