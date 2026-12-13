import assert from "node:assert/strict"
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { AGENT_MODELS } from "../../src/agents.ts"
import { seedConversation } from "../turns.ts"

const OVERRIDE =
  "arn:aws:bedrock:nessa-eval-region-1:000000000000:application-inference-profile/nessa-eval"

function record(value: unknown): Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {}
}

export default story(
  {
    rule: "HOSTRT-026",
    scenario: "model-reported-by-override-id",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const model = AGENT_MODELS.claude
    const account = join(world.server.directory, "home", ".claude")
    await world.server.restart({
      whileStopped: () => {
        mkdirSync(account, { recursive: true })
        writeFileSync(
          join(account, "settings.json"),
          JSON.stringify({
            modelOverrides: { [model]: OVERRIDE },
            availableModels: [model],
          }),
        )
      },
    })
    const client = await people.owner.app()
    const claude = world.agent("claude")
    await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "a turn on a model the agent names by its override id",
      abort,
    )
    const opened = (await claude.frames())
      .filter((each) => each.direction === "sent")
      .map((each) => record(record(each.frame).result))
      .findLast((result) => Array.isArray(result.configOptions))
    const options = (opened?.configOptions ?? []) as readonly Record<string, unknown>[]
    const shown = options.find((option) => option.id === "model")?.currentValue
    assert.equal(
      shown,
      OVERRIDE,
      "the agent reported the requested model by its override id",
    )
  },
)
