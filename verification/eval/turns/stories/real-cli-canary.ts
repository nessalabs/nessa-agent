import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, realCli, story } from "../../src/index.ts"

export default story(
  {
    rule: "EVALWORLD-023",
    scenario: "real-cli-configured-on-gateway",
    needs: ["world.local", "agent.realCli"],
    world: {
      gateway: gateway.local(),
      agents: { claude: realCli.claude() },
    },
  },
  async ({ world }) => {
    const configPath = join(world.gateway?.namespace ?? "", "config.json")
    const config = JSON.parse(readFileSync(configPath, "utf8")) as {
      agents?: { runtimes?: Record<string, { command?: string }> }
    }
    const command = config.agents?.runtimes?.claude?.command ?? ""
    assert.match(command, /claude-agent-acp$/)
  },
)
