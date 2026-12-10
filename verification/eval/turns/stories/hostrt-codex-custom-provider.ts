import assert from "node:assert/strict"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation } from "../turns.ts"

const KEY_NAME = "NESSA_EVAL_CORP_KEY"
const KEY_VALUE = "nessa-eval-corp-key-value"
const PROVIDER = "nessa-eval-corp"

type Launch = {
  readonly environment: readonly string[]
  readonly provider: string | null
}

type Readiness = { readonly id: string; readonly readiness: string }

const config = `model_provider = "${PROVIDER}"

[model_providers.${PROVIDER}]
name = "Eval corp"
base_url = "https://llm.corp.invalid/v1"
env_key = "${KEY_NAME}"
`

function launches(control: string): Launch[] {
  const file = join(control, "launches.jsonl")
  if (!existsSync(file)) return []
  return readFileSync(file, "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => JSON.parse(line) as Launch)
}

export default story(
  {
    rule: "HOSTRT-013",
    scenario: "codex-custom-provider",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local({ environment: { [KEY_NAME]: KEY_VALUE } }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const home = join(world.server.directory, "home", ".codex")
    await world.server.restart({
      whileStopped: () => {
        mkdirSync(home, { recursive: true })
        writeFileSync(join(home, "config.toml"), config)
      },
    })
    assert.ok(!existsSync(join(home, "auth.json")), "nothing signed in to OpenAI")

    const served = world.gateway
    assert.ok(served !== undefined, "local gateway must be running")
    const route = new URL("/onboarding/agents", served.url).href
    const codexOnRoute = async () => {
      const response = await fetch(route, { headers: { accept: "application/json" } })
      if (response.status !== 200) return undefined
      const body = (await response.json()) as { agents: readonly Readiness[] }
      return body.agents.find((each) => each.id === "codex")?.readiness
    }
    await waitFor(
      codexOnRoute,
      (readiness) => readiness === "ready",
      abort,
      "codex on its own provider to read ready with no OpenAI sign-in",
    )

    const client = await people.owner.app()
    const status = JSON.stringify(await client.agents.runtimeStatus())
    assert.ok(!status.includes(KEY_VALUE), "runtime status names no key value")

    const codex = world.agent("codex")
    await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "a turn on a custom provider",
      abort,
    )

    const turn = launches(join(world.controlDir, "..", "agents", "codex")).at(-1)
    assert.ok(turn !== undefined, "the codex adapter recorded its launch")
    assert.ok(turn.environment.includes(KEY_NAME), `the launch carries ${KEY_NAME}`)
    assert.equal(turn.provider, PROVIDER)
  },
)
