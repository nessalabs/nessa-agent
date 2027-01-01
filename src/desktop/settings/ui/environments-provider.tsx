import { createContext, useMemo, type ReactNode } from "react"
import { type CloudSources } from "../../cloud"
import type { Agent37Gateway } from "../adapters/agent37-gateway"
import type { AgentRuntimesGateway } from "../adapters/agent-runtimes-gateway"
import type { AwayKeysGateway } from "../adapters/away-keys-gateway"
import type { BoatGateway } from "../adapters/boat-gateway"
import { type EnvironmentChatSettings } from "../adapters/environment-settings-gateway"
import type { DecisionSettingsGateway } from "../adapters/decision-settings-gateway"
import type { GithubGateway } from "../adapters/github-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import type { NessaCloudWebhooksGateway } from "../adapters/nessa-cloud-webhooks-gateway"
import type { RentedMachinesGateway } from "../adapters/rented-machines-gateway"
import type { ReplyStyleGateway } from "../adapters/reply-style-gateway"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import type { WorktreeSettingsGateway } from "../adapters/worktree-settings-gateway"
import { type EnvironmentList } from "../application/environment-settings"
import type { EnterpriseAdmin, EnterpriseGateway } from "../enterprise"
import type { AgentRuntimesHost } from "./agent-runtimes-context"
import { type AgentDescriptionsOf } from "./agent-runtimes-provider"
import { DecisionSettingsProvider } from "./settings-wiring"

export interface WorkspaceSettingsGateways {
  readonly mcpServers: McpServersGateway
  readonly agentRuntimes: AgentRuntimesGateway
  readonly boat: BoatGateway
  readonly nessaCloud: NessaCloudGateway
  readonly cloud: CloudSources
  readonly nessaCloudWebhooks: NessaCloudWebhooksGateway
  readonly agent37: Agent37Gateway
  readonly rentedMachines: RentedMachinesGateway
  readonly awayKeys: AwayKeysGateway
  readonly github: GithubGateway
  readonly teams: TeamsGateway
  readonly usage: UsageGateway
  readonly enterprise: EnterpriseGateway
  readonly enterpriseAdmin: EnterpriseAdmin
  readonly decisionSettings: DecisionSettingsGateway
  readonly replyStyle: ReplyStyleGateway
  readonly worktreeSettings: WorktreeSettingsGateway
}

export type EnvironmentGateways = Omit<
  WorkspaceSettingsGateways,
  "teams" | "usage" | "enterprise" | "enterpriseAdmin"
>

export interface SettingsEnvironments {
  readonly chat: EnvironmentChatSettings
  readonly environments: EnvironmentList
  readonly descriptionsOf: AgentDescriptionsOf | undefined
  gatewaysOf(id: string): EnvironmentGateways
}

export interface EnvironmentsWiring {
  readonly source: SettingsEnvironments | undefined
  readonly runtimes: {
    readonly host: AgentRuntimesHost
    readonly pickFile?: () => Promise<string | null>
    readonly newId: () => string
  }
}

export const EnvironmentsContext = createContext<EnvironmentsWiring | undefined>(
  undefined,
)

export type WorktreesOf = (gatewayId: string) => WorktreeSettingsGateway

export const WorktreesOfContext = createContext<WorktreesOf | undefined>(undefined)

export function EnvironmentsProvider({
  source,
  worktreesOf,
  decisions,
  host,
  pickFile,
  newId,
  children,
}: EnvironmentsWiring["runtimes"] & {
  readonly source: SettingsEnvironments | undefined
  readonly worktreesOf?: WorktreesOf | undefined
  readonly decisions: DecisionSettingsGateway | undefined
  readonly children: ReactNode
}) {
  const wiring = useMemo(
    () => ({ source, runtimes: { host, pickFile, newId } }),
    [source, host, pickFile, newId],
  )
  return (
    <EnvironmentsContext.Provider value={wiring}>
      <WorktreesOfContext.Provider value={worktreesOf}>
        <DecisionSettingsProvider gateway={decisions}>
          {children}
        </DecisionSettingsProvider>
      </WorktreesOfContext.Provider>
    </EnvironmentsContext.Provider>
  )
}
