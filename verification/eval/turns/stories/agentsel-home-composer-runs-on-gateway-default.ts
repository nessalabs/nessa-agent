import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const STEP_MS = 30_000
const REPLY = "answered on codex"

export default story(
  {
    rule: "AGENTSEL-011",
    scenario: "home-composer-runs-on-gateway-default",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const catalog = await client.calls.agents.list()
    assert.equal(catalog.defaultAgent, "codex")
    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: [REPLY] }, { do: "end" }],
    })
    const before = new Set(
      (await client.calls.sessions.list()).conversations.map((row) => row.conversationId),
    )
    const window = await people.owner.window("chromium")
    const field = window.page.getByRole("textbox", { name: "Message" }).first()
    await field.waitFor({ state: "visible", timeout: STEP_MS })
    await field.fill("start on the gateway's agent")
    await window.page
      .getByRole("button", { name: "Send" })
      .first()
      .click({ timeout: STEP_MS })
    const settled = await waitFor(
      async () => ({
        listed: (await client.calls.sessions.list()).conversations.filter(
          (row) => !before.has(row.conversationId),
        ),
        refused: await window.page.getByText("Agent needs setup").count(),
      }),
      (seen) => seen.listed.length > 0 || seen.refused > 0,
      abort,
      "the chat typed into the home composer to be listed or refused",
    )
    assert.equal(
      settled.refused,
      0,
      "the home composer's chat needs an agent the gateway does not run",
    )
    const [made] = settled.listed
    assert.equal(settled.listed.length, 1)
    const view = await waitFor(
      () => client.calls.sessions.get({ conversationId: made.conversationId }),
      (read) => read.runtime !== undefined,
      abort,
      "the chat's agent to be known",
    )
    assert.equal(view.runtime?.agent, "codex")
    assert.equal(
      view.runtime?.model,
      catalog.agents.find((agent) => agent.agent === "codex")?.defaultModel,
    )
    await window.page.getByText(REPLY).first().waitFor({ timeout: STEP_MS })
    assert.equal(await window.page.getByText("Agent needs setup").count(), 0)
    assert.deepEqual(window.errors(), [])
  },
)
