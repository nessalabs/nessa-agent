import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { chat, openChat, openModelPicker } from "../pages/chat.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "AGENTSEL-001",
    scenario: "picker-names-described-agents",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const client = await people.owner.app()
    const described = (await client.calls.agents.listDetails()).agents
    const names = described.map((agent) => agent.name)
    assert.equal(new Set(names).size, names.length, `agents.describe repeats: ${names}`)
    const configured = (await client.calls.agents.list()).agents.map(
      (agent) => agent.agent,
    )
    assert.ok(configured.length > 0, "the world configured no agent")
    assert.deepEqual(
      configured.filter((name) => !names.includes(name)),
      [],
      "agents.list configures undescribed agents",
    )
    assert.deepEqual(
      names.filter((name) => configured.includes(name)),
      configured,
      "agents.list is not in descriptor order",
    )
    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["here"] }, { do: "end" }],
    })
    const created = await newChat(client, { agent: "codex" })
    await sendText(client, created.conversationId, "pick a model")
    const window = await people.owner.window("chromium")
    const dock = await openChat(window.page, created.conversationId)
    const picker = await openModelPicker(window.page, dock)
    const displayNames = described.map((agent) => agent.displayName)
    for (const agent of described.filter((each) => configured.includes(each.name))) {
      const item = picker.locator(
        `${chat.modelRail}[data-filter="${agent.catalogProvider}"]`,
      )
      assert.equal(
        await item.count(),
        1,
        `the picker does not list ${agent.displayName}'s models once`,
      )
      const label = ((await item.getAttribute("title")) ?? "").trim()
      assert.ok(
        label !== "",
        `the picker lists ${agent.displayName}'s models with no name`,
      )
      assert.ok(
        label === agent.displayName ||
          (label !== agent.catalogProvider &&
            !displayNames.some(
              (name) => name !== agent.displayName && label.includes(name),
            )),
        `the picker lists ${agent.displayName}'s models under ${JSON.stringify(label)}`,
      )
    }
    await window.page.keyboard.press("Escape")
    await picker.waitFor({ state: "hidden" })
    assert.deepEqual(window.errors(), [])
  },
)
