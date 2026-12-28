import { createContext } from "react"
import type { AgentRuntimeStatus } from "@nessa/client/internal"
import type { RuntimeCommandProblem } from "../adapters/agent-runtimes-gateway"
import type { CatalogLaunch } from "../model/catalog-enable"

export interface AgentRuntimesHost {
  readonly kind: "local" | "remote"
  readonly name: string
}

export interface AgentRuntimesSource {
  readonly host: AgentRuntimesHost
  readonly names: Readonly<Record<string, string>>
  readonly listed: boolean
  readonly agents: readonly AgentRuntimeStatus[]
  isChecking(agent: string): boolean
  isUpdating(agent: string): boolean
  recheck(agent?: string): Promise<RuntimeCommandProblem | undefined>
  update(agent?: string): Promise<RuntimeCommandProblem | undefined>
  choosePath(
    agent: string,
    path: string | null,
  ): Promise<RuntimeCommandProblem | undefined>
  readonly pickFile?: () => Promise<string | null>
  readonly catalog?: readonly CatalogLaunch[]
  isEnabling?(agent: string): boolean
  setEnabled?(
    agent: string,
    enabled: boolean,
    launchDigest: string,
  ): Promise<RuntimeCommandProblem | undefined>
}

export function canUpdate(status: AgentRuntimeStatus): boolean {
  return status.update !== undefined && status.update !== "running"
}

export const AgentRuntimesContext = createContext<AgentRuntimesSource | undefined>(
  undefined,
)
