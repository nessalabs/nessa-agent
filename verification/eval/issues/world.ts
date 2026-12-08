import type { Capability, WorldShape } from "../src/api.ts"
import { gateway, mock } from "../src/index.ts"
import { acknowledgedRecords } from "./records/acknowledged.ts"
import { issueRecords } from "./records/issues.ts"

export const GATEWAY_ONLY: readonly Capability[] = ["world.local", "records.read"]

export const WITH_PROJECTS: readonly Capability[] = [...GATEWAY_ONLY, "agent.mock"]

export const LEAD_AGENT = "claude"

export const gatewayWorld = (): WorldShape => ({
  gateway: gateway.local(),
  records: [issueRecords, acknowledgedRecords],
})

export const agentWorld = (): WorldShape => ({
  ...gatewayWorld(),
  agents: { [LEAD_AGENT]: mock.claude() },
})
