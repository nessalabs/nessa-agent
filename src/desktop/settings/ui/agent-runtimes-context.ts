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
  recheck(agent?: string): Promise<RuntimeCommandProblem | undefined>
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

export const AgentRuntimesContext = createContext<AgentRuntimesSource | undefined>(
  undefined,
)
