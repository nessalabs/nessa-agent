import type { ReactNode } from "react"
import { createContext, useContext, useEffect, useState } from "react"
import { ContactAvatar } from "@nessa-ui/react/message-actions/contact-avatar"
import type {
  GatewayRegistryPort,
  SshHostsController,
  SshHostsView,
} from "../../workspace"
import type { VoiceKeyGateway } from "../../voice/adapters/voice-gateway"
import type { Agent37Gateway } from "../adapters/agent37-gateway"
import type { BoatGateway } from "../adapters/boat-gateway"
import type { CookieHelpersSource } from "../adapters/cookie-helpers-source"
import type { DecisionSettingsGateway } from "../adapters/decision-settings-gateway"
import type { GithubGateway } from "../adapters/github-gateway"
import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NativeHooksGateway } from "../adapters/native-hooks-gateway"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import type { NessaCloudWebhooksGateway } from "../adapters/nessa-cloud-webhooks-gateway"
import type { LaunchSourcesGateway } from "../adapters/launch-sources-gateway"
import type { PermissionRulesGateway } from "../adapters/permission-rules-gateway"
import type { AwayKeysGateway } from "../adapters/away-keys-gateway"
import type { RentedMachinesGateway } from "../adapters/rented-machines-gateway"
import type { ReplyStyleGateway } from "../adapters/reply-style-gateway"
import type { TerminalResumeGateway } from "../adapters/terminal-resume-gateway"
import { autoPickWords } from "../model/decision-wait"

export const CookieHelpersContext = createContext<CookieHelpersSource | undefined>(
  undefined,
)

export const LeaveSettings = createContext<() => void>(() => undefined)

export interface McpServersWiring {
  readonly gateway: McpServersGateway | undefined
  readonly openConfig: (() => Promise<void>) | undefined
}

export const McpServersContext = createContext<McpServersWiring>({
  gateway: undefined,
  openConfig: undefined,
})

export function McpServersProvider({
  gateway,
  openConfig,
  children,
}: {
  gateway: McpServersGateway | undefined
  openConfig?: () => Promise<void>
  children: ReactNode
}) {
  return (
    <McpServersContext.Provider value={{ gateway, openConfig }}>
      {children}
    </McpServersContext.Provider>
  )
}

export function McpServersOf({
  gateway,
  local,
  children,
}: {
  gateway: McpServersGateway | undefined
  local: boolean
  children: ReactNode
}) {
  const { openConfig } = useContext(McpServersContext)
  return (
    <McpServersProvider gateway={gateway} openConfig={local ? openConfig : undefined}>
      {children}
    </McpServersProvider>
  )
}

export const LinkedDevicesContext = createContext<LinkedDevicesGateway | undefined>(
  undefined,
)

export function LinkedDevicesProvider({
  gateway,
  children,
}: {
  gateway: LinkedDevicesGateway | undefined
  children: ReactNode
}) {
  return (
    <LinkedDevicesContext.Provider value={gateway}>
      {children}
    </LinkedDevicesContext.Provider>
  )
}

export const GatewayRegistryContext = createContext<GatewayRegistryPort | undefined>(
  undefined,
)

export function GatewayRegistryProvider({
  registry,
  sshHosts,
  children,
}: {
  registry: GatewayRegistryPort | undefined
  sshHosts?: SshHostsController
  children: ReactNode
}) {
  return (
    <GatewayRegistryContext.Provider value={registry}>
      <SshHostsProvider hosts={sshHosts}>{children}</SshHostsProvider>
    </GatewayRegistryContext.Provider>
  )
}

export function useGatewayRegistry() {
  return useContext(GatewayRegistryContext)
}

/** Draws a GitHub account's picture, or `login`'s initial when there is none or it fails to load. */
export type GithubAvatar = (props: { id: number; login: string }) => ReactNode

/** The account's initial, and no request: the row without a composed picture. */
const initialOnly: GithubAvatar = ({ login }) => (
  <ContactAvatar name={login} className="settings-github-avatar" />
)

export const GithubContext = createContext<{
  gateway: GithubGateway | undefined
  avatar: GithubAvatar
}>({ gateway: undefined, avatar: initialOnly })

export function GithubProvider({
  gateway,
  avatar = initialOnly,
  children,
}: {
  gateway: GithubGateway | undefined
  avatar?: GithubAvatar
  children: ReactNode
}) {
  return (
    <GithubContext.Provider value={{ gateway, avatar }}>
      {children}
    </GithubContext.Provider>
  )
}

export const VoiceKeyContext = createContext<VoiceKeyGateway | undefined>(undefined)

export function VoiceKeyProvider({
  gateway,
  children,
}: {
  gateway: VoiceKeyGateway | undefined
  children: ReactNode
}) {
  return <VoiceKeyContext.Provider value={gateway}>{children}</VoiceKeyContext.Provider>
}

export const NativeHooksContext = createContext<NativeHooksGateway | undefined>(undefined)

export function NativeHooksProvider({
  gateway,
  cookieHelpers,
  children,
}: {
  gateway: NativeHooksGateway | undefined
  cookieHelpers?: CookieHelpersSource
  children: ReactNode
}) {
  return (
    <NativeHooksContext.Provider value={gateway}>
      <CookieHelpersContext.Provider value={cookieHelpers}>
        {children}
      </CookieHelpersContext.Provider>
    </NativeHooksContext.Provider>
  )
}

export const LaunchSourcesContext = createContext<LaunchSourcesGateway | undefined>(
  undefined,
)

const MockAgentsAvailableContext = createContext<boolean>(false)

export function useMockAgentsAvailable(): boolean {
  return useContext(MockAgentsAvailableContext)
}

export function LaunchSourcesProvider({
  gateway,
  available = gateway !== undefined,
  children,
}: {
  gateway: LaunchSourcesGateway | undefined
  available?: boolean
  children: ReactNode
}) {
  return (
    <MockAgentsAvailableContext.Provider value={available}>
      <LaunchSourcesContext.Provider value={available ? gateway : undefined}>
        {children}
      </LaunchSourcesContext.Provider>
    </MockAgentsAvailableContext.Provider>
  )
}

export const DecisionSettingsContext = createContext<DecisionSettingsGateway | undefined>(
  undefined,
)

export function DecisionSettingsProvider({
  gateway,
  children,
}: {
  gateway: DecisionSettingsGateway | undefined
  children: ReactNode
}) {
  return (
    <DecisionSettingsContext.Provider value={gateway}>
      {children}
    </DecisionSettingsContext.Provider>
  )
}

export const PermissionRulesContext = createContext<PermissionRulesGateway | undefined>(
  undefined,
)

export function PermissionRulesProvider({
  gateway,
  children,
}: {
  gateway: PermissionRulesGateway | undefined
  children: ReactNode
}) {
  return (
    <PermissionRulesContext.Provider value={gateway}>
      {children}
    </PermissionRulesContext.Provider>
  )
}

export const TerminalResumeContext = createContext<TerminalResumeGateway | undefined>(
  undefined,
)

export function TerminalResumeProvider({
  gateway,
  children,
}: {
  gateway: TerminalResumeGateway | undefined
  children: ReactNode
}) {
  return (
    <TerminalResumeContext.Provider value={gateway}>
      {children}
    </TerminalResumeContext.Provider>
  )
}

export const SshHostsContext = createContext<SshHostsController | undefined>(undefined)

export function useSshHosts(
  following = true,
  listing = following,
): {
  readonly hosts: SshHostsController | undefined
  readonly view: SshHostsView | undefined
} {
  const hosts = useContext(SshHostsContext)
  const [view, setView] = useState<SshHostsView | undefined>(() => hosts?.view())
  useEffect(() => {
    if (!hosts || !following) return
    const stop = hosts.subscribe(setView)
    void hosts.sync()
    if (listing) void hosts.list()
    return stop
  }, [hosts, following, listing])
  return { hosts, view }
}

export function SshHostsProvider({
  hosts,
  children,
}: {
  hosts: SshHostsController | undefined
  children: ReactNode
}) {
  return <SshHostsContext.Provider value={hosts}>{children}</SshHostsContext.Provider>
}

export const NessaCloudContext = createContext<NessaCloudGateway | undefined>(undefined)

export function NessaCloudProvider({
  gateway,
  children,
}: {
  gateway: NessaCloudGateway | undefined
  children: ReactNode
}) {
  return (
    <NessaCloudContext.Provider value={gateway}>{children}</NessaCloudContext.Provider>
  )
}

export const NessaCloudWebhooksContext = createContext<
  NessaCloudWebhooksGateway | undefined
>(undefined)

export function NessaCloudWebhooksProvider({
  gateway,
  children,
}: {
  gateway: NessaCloudWebhooksGateway | undefined
  children: ReactNode
}) {
  return (
    <NessaCloudWebhooksContext.Provider value={gateway}>
      {children}
    </NessaCloudWebhooksContext.Provider>
  )
}

export function useAutoPickWords(projectId: string | undefined): string | undefined {
  const gateway = useContext(DecisionSettingsContext)
  const [words, setWords] = useState<string>()
  useEffect(() => {
    if (!gateway) return
    let live = true
    gateway.read(projectId).then(
      (settings) => {
        if (live) setWords(autoPickWords(settings))
      },
      () => {},
    )
    return () => {
      live = false
    }
  }, [gateway, projectId])
  return words
}

export const Agent37Context = createContext<Agent37Gateway | undefined>(undefined)

export function Agent37Provider({
  gateway,
  children,
}: {
  gateway?: Agent37Gateway
  children: ReactNode
}) {
  return <Agent37Context.Provider value={gateway}>{children}</Agent37Context.Provider>
}

export function useAgent37Gateway() {
  return useContext(Agent37Context)
}

export const BoatContext = createContext<BoatGateway | undefined>(undefined)

export function BoatProvider({
  gateway,
  children,
}: {
  gateway?: BoatGateway
  children: ReactNode
}) {
  return <BoatContext.Provider value={gateway}>{children}</BoatContext.Provider>
}

export function useBoatGateway() {
  return useContext(BoatContext)
}

export const AwayKeysContext = createContext<AwayKeysGateway | undefined>(undefined)

export const RentedMachinesContext = createContext<RentedMachinesGateway | undefined>(
  undefined,
)

export function RentedMachinesProvider({
  gateway,
  awayKeys,
  children,
}: {
  gateway?: RentedMachinesGateway
  awayKeys?: AwayKeysGateway
  children: ReactNode
}) {
  return (
    <RentedMachinesContext.Provider value={gateway}>
      <AwayKeysContext.Provider value={awayKeys}>{children}</AwayKeysContext.Provider>
    </RentedMachinesContext.Provider>
  )
}

export const ReplyStyleContext = createContext<ReplyStyleGateway | undefined>(undefined)

export function ReplyStyleProvider({
  gateway,
  children,
}: {
  gateway?: ReplyStyleGateway
  children: ReactNode
}) {
  return (
    <ReplyStyleContext.Provider value={gateway}>{children}</ReplyStyleContext.Provider>
  )
}

export function useReplyStyleGateway() {
  return useContext(ReplyStyleContext)
}
