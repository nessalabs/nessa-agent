import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const fixturePath = join(root, "protocol/defaults/agents-listed-fixture.json")

function listedFixture(
  catalog = JSON.parse(readFileSync(join(root, "catalog/models.json"), "utf8")),
  described = JSON.parse(
    readFileSync(join(root, "protocol/defaults/agents-described.json"), "utf8"),
  ),
) {
  const agents = described.items.flatMap((agent) => {
    const models = catalog.models
      .filter((model) => model.provider === agent.catalogProvider)
      .map((model) => ({
        modelId: model.modelId,
        displayName: model.displayName,
        maxContextWindowTokens: model.maxContextWindowTokens,
        reasoning: model.reasoning !== null && model.reasoning !== undefined,
        imageInput: model.input?.image === true,
        approvalModes: [],
        effortLevels: model.reasoning?.effortLevels ?? [],
        startLevels: (model.reasoning?.effortLevels ?? []).filter(
          (level) => level !== "none",
        ),
        fastMode: model.fastMode === true,
      }))
    if (models.length === 0) return []
    const defaultModel = models.some(
      (model) => model.modelId === agent.composerDefaultModel,
    )
      ? agent.composerDefaultModel
      : models[0].modelId
    return [{ agent: agent.name, defaultModel, models, launchSource: "default" }]
  })
  const first = described.items.find((agent) => agent.offeredAtSetup)?.name
  return {
    items: agents,
    defaultAgent: agents.some((entry) => entry.agent === first) ? first : agents[0].agent,
    nativeHooks: { claude: "on", codex: "on" },
    launchSources: [],
    runtimes: [],
    catalog: { revision: 1, source: "baseline", overrideState: "none" },
    snapshotId: 1,
    gatewayEpoch: "00000000000000000000000000000000",
  }
}

test("the listed fixture is the compiled catalog's models for every described agent", () => {
  assert.deepEqual(
    JSON.parse(readFileSync(fixturePath, "utf8")),
    listedFixture(),
    "protocol/defaults/agents-listed-fixture.json no longer matches catalog/models.json",
  )
})
