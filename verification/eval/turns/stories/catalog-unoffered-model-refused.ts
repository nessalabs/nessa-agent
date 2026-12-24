import assert from "node:assert/strict"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"

const ALIAS = "global.openai.gpt-6-astra"
const UNOFFERED = "gpt-5.6-sol"

const CHOICES = JSON.stringify({
  codex: {
    configOptions: [
      {
        id: "model",
        type: "select",
        currentValue: ALIAS,
        options: [{ value: ALIAS, name: "GPT-6-Astra" }],
      },
    ],
  },
})

function records(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true, recursive: true })
    .filter(
      (entry) =>
        entry.isFile() && entry.parentPath.endsWith(join("audit", "model-offer")),
    )
    .map((entry) => readFileSync(join(entry.parentPath, entry.name), "utf8"))
}

export default story(
  {
    rule: "CATALOG-036",
    scenario: "a-model-the-account-does-not-offer-is-refused-before-the-turn",
    needs: ["world.local", "agent.mock", "catalog.modelChoices"],
    world: {
      gateway: gateway.local({ environment: { NESSA_EVAL_MODEL_CHOICES: CHOICES } }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const codex = (await client.calls.agents.list()).agents.find(
      (agent) => agent.agent === "codex",
    )
    const ids = codex?.models.map((model) => model.modelId) ?? []
    assert.ok(
      ids.includes("gpt-6-astra"),
      "GPT-6 Astra stays offered under its catalog ID",
    )
    assert.ok(
      !ids.includes(ALIAS),
      "the provider's own ID is not listed as a model of its own",
    )
    assert.ok(!ids.includes(UNOFFERED), "a model the account does not list is left out")
    assert.deepEqual(records(world.gateway.directory), [])

    await assert.rejects(newChat(client, { agent: "codex", model: UNOFFERED }), {
      code: "model_not_offered_by_provider",
    })
    const written = records(world.gateway.directory).map(
      (text) => JSON.parse(text) as Record<string, unknown>,
    )
    assert.equal(written.length, 1, "one refusal, one record")
    assert.equal(written[0].kind, "model_not_offered_by_provider")
    const target = written[0].target as Record<string, unknown>
    assert.equal(target.agent, "codex")
    assert.equal(target.model, UNOFFERED)
    assert.equal(written[0].outcome, "refused")
  },
)
