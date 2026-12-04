import { mkdtempSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { MODELS } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { stressScenario } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CannotRun } from "../lib/cli.mjs"
import { seedOrg } from "../lib/enterprise-org.mjs"
import { startReplicaPair } from "../lib/replica-pair.mjs"

const INSTANCE = "enterprise-org"

async function seedOn(pair, provider, identity) {
  const leader = await pair.leader()
  const admin = await pair.connect(leader)
  try {
    return await seedOrg(admin, provider, {
      gateway: { url: leader.url },
      instance: pair.instance,
      agent: pair.agent,
      model: MODELS[pair.agent],
      identity,
    })
  } catch (error) {
    admin.close()
    throw error
  }
}

export default {
  name: "enterpriseOrg",
  needs: ["modelProvider", "egressProxy"],
  async start(context) {
    if (!context.postgres)
      throw new CannotRun("enterpriseOrg: no Postgres URL (NESSA_STRESS_POSTGRES_URL)")
    const provider = context.fixtures.modelProvider
    const identity = "local"
    if (context.harness === "pair") {
      let seeding = null
      context.defer(async () => {
        const seeded = await seeding?.catch(() => null)
        seeded?.close()
        seeded?.admin.close()
      })
      return {
        environment: {},
        org(pair) {
          seeding ??= seedOn(pair, provider, identity)
          return seeding
        },
      }
    }
    const agent = context.agent ?? "claude"
    const scratch = mkdtempSync(join(context.directory, "enterprise-org-"))
    const scenario = join(scratch, "stress.json")
    writeFileSync(scenario, JSON.stringify(stressScenario({ agent })))
    const pair = await startReplicaPair({
      postgres: context.postgres,
      agent,
      scenario,
      instance: INSTANCE,
      environment: context.environment,
    })
    context.defer(() => pair.close())
    const org = await seedOn(pair, provider, identity)
    context.defer(() => {
      org.close()
      org.admin.close()
    })
    return { pair, org, environment: {} }
  },
}
