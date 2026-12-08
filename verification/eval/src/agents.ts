import type { AgentHandle, FaultKind } from "./api.ts"
import { NotReachedError } from "./api.ts"

export const AGENT_HANDLES = false

export function agentHandle(): AgentHandle {
  throw new NotReachedError(["agent.mock"])
}

export function agentFault(_kind: Extract<FaultKind, "agentCrash" | "agentHang">): never {
  throw new NotReachedError(["agent.mock"])
}
