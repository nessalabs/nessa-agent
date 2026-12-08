import type { Capability, WorldShape } from "../src/api.ts"
import { gateway } from "../src/index.ts"
import { issueRecords } from "./records/issues.ts"

export const GATEWAY_ONLY: readonly Capability[] = ["world.local", "records.read"]

export const WITH_PROJECTS: readonly Capability[] = [...GATEWAY_ONLY, "agent.mock"]

export const gatewayWorld = (): WorldShape => ({
  gateway: gateway.local(),
  records: [issueRecords],
})
