import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { DecisionSettings } from "@nessa/client"
import {
  ActiveWorkspaceProvider,
  LOCAL_GATEWAY_ID,
  useActiveWorkspaceController,
} from "../../workspace"
import type { Agent37Gateway } from "../adapters/agent37-gateway"
import type { AgentRuntimesGateway } from "../adapters/agent-runtimes-gateway"
import type { BoatGateway } from "../adapters/boat-gateway"
import {
  decisionEnvironments,
  replyEnvironments,
  type NessaReplyStyles,
} from "../adapters/environment-settings-gateway"
import type { DecisionSettingsGateway } from "../adapters/decision-settings-gateway"
import type { GithubGateway } from "../adapters/github-gateway"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import type { NessaCloudWebhooksGateway } from "../adapters/nessa-cloud-webhooks-gateway"
import type { ReplyStyleGateway } from "../adapters/reply-style-gateway"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { workspaceSeenAs } from "../application/environment-workspace"
import {
  createEnvironmentValues,
  type EnvironmentList,
  type EnvironmentSettings,
} from "../application/environment-settings"
import type { EnterpriseGateway } from "../enterprise"
import type { Environment } from "../model/environment-reach"
import {
  environmentNote,
  missedBy,
  readField,
  unreadIn,
  type EnvironmentRecords,
  type FieldReading,
  type Values,
} from "../model/environment-values"
import type { AgentRuntimesHost } from "./agent-runtimes-context"
import { AgentRuntimesProvider } from "./agent-runtimes-provider"
import {
  Agent37Provider,
  BoatProvider,
  DecisionSettingsContext,
  DecisionSettingsProvider,
  GatewayRegistryContext,
  GithubContext,
  GithubProvider,
  McpServersOf,
  NessaCloudProvider,
  NessaCloudWebhooksProvider,
  useReplyStyleGateway,
} from "./settings-wiring"
import { TeamsProvider } from "./teams-context"

export interface WorkspaceSettingsGateways {
  readonly mcpServers: McpServersGateway
  readonly agentRuntimes: AgentRuntimesGateway
  readonly boat: BoatGateway
  readonly nessaCloud: NessaCloudGateway
  readonly nessaCloudWebhooks: NessaCloudWebhooksGateway
  readonly agent37: Agent37Gateway
  readonly github: GithubGateway
  readonly teams: TeamsGateway
  readonly usage: UsageGateway
  readonly enterprise: EnterpriseGateway
  readonly decisionSettings: DecisionSettingsGateway
  readonly replyStyle: ReplyStyleGateway
}

export interface SettingsEnvironments {
  readonly environments: EnvironmentList
  gatewaysOf(id: string): WorkspaceSettingsGateways
}

interface EnvironmentsWiring {
  readonly source: SettingsEnvironments | undefined
  readonly runtimes: {
    readonly host: AgentRuntimesHost
    readonly pickFile?: () => Promise<string | null>
    readonly newId: () => string
  }
}

const EnvironmentsContext = createContext<EnvironmentsWiring | undefined>(undefined)

export function EnvironmentsProvider({
  source,
  decisions,
  host,
  pickFile,
  newId,
  children,
}: EnvironmentsWiring["runtimes"] & {
  readonly source: SettingsEnvironments | undefined
  readonly decisions: DecisionSettingsGateway | undefined
  readonly children: ReactNode
}) {
  const wiring = useMemo(
    () => ({ source, runtimes: { host, pickFile, newId } }),
    [source, host, pickFile, newId],
  )
  return (
    <EnvironmentsContext.Provider value={wiring}>
      <DecisionSettingsProvider gateway={decisions}>{children}</DecisionSettingsProvider>
    </EnvironmentsContext.Provider>
  )
}

const alone: readonly Environment[] = [
  { id: LOCAL_GATEWAY_ID, name: "This Mac", online: true, keepsPeople: true },
]
const onlyThis: EnvironmentList = { list: () => alone, subscribe: () => () => {} }

function sameList(a: readonly Environment[], b: readonly Environment[]): boolean {
  return (
    a.length === b.length &&
    a.every((each, at) => {
      const other = b[at]
      return (
        each.id === other.id &&
        each.name === other.name &&
        each.online === other.online &&
        each.keepsPeople === other.keepsPeople
      )
    })
  )
}

export function useEnvironments(): readonly Environment[] {
  const list = useContext(EnvironmentsContext)?.source?.environments ?? onlyThis
  const [held, setHeld] = useState(() => list.list())
  useEffect(() => {
    const read = () =>
      setHeld((last) => {
        const next = list.list()
        return sameList(last, next) ? last : next
      })
    const stop = list.subscribe(read)
    read()
    return stop
  }, [list])
  return held
}

export function EnvironmentScope({
  id,
  children,
}: {
  id: string | undefined
  children: ReactNode
}) {
  const wiring = useContext(EnvironmentsContext)
  if (id === undefined || !wiring?.source) return children
  return (
    <ScopedTo key={id} id={id} source={wiring.source} runtimes={wiring.runtimes}>
      {children}
    </ScopedTo>
  )
}

function ScopedTo({
  id,
  source,
  runtimes,
  children,
}: {
  id: string
  source: SettingsEnvironments
  runtimes: EnvironmentsWiring["runtimes"]
  children: ReactNode
}) {
  const base = useActiveWorkspaceController()
  const registry = useContext(GatewayRegistryContext)
  const controller = useMemo(
    () => base && registry && workspaceSeenAs(base, registry, id),
    [base, registry, id],
  )
  const gateways = source.gatewaysOf(id)
  const { avatar } = useContext(GithubContext)
  return (
    <ActiveWorkspaceProvider controller={controller}>
      <McpServersOf gateway={gateways.mcpServers} local={id === LOCAL_GATEWAY_ID}>
        <AgentRuntimesProvider gateway={gateways.agentRuntimes} {...runtimes}>
          <BoatProvider gateway={gateways.boat}>
            <NessaCloudProvider gateway={gateways.nessaCloud}>
              <NessaCloudWebhooksProvider gateway={gateways.nessaCloudWebhooks}>
                <TeamsProvider
                  gateway={gateways.teams}
                  usage={gateways.usage}
                  enterprise={gateways.enterprise}
                >
                  <Agent37Provider gateway={gateways.agent37}>
                    <GithubProvider gateway={gateways.github} avatar={avatar}>
                      {children}
                    </GithubProvider>
                  </Agent37Provider>
                </TeamsProvider>
              </NessaCloudWebhooksProvider>
            </NessaCloudProvider>
          </BoatProvider>
        </AgentRuntimesProvider>
      </McpServersOf>
    </ActiveWorkspaceProvider>
  )
}

export const EnvironmentTarget = createContext<string | undefined>(undefined)

export interface EnvironmentField<T> {
  readonly reading: FieldReading<T>
  readonly note: string | undefined
}

export interface EnvironmentValuesHere<V extends Values> {
  readonly target: string | undefined
  field<K extends keyof V>(key: K): EnvironmentField<V[K]>
  readonly unread: string | undefined
  readonly missed: string | undefined
  change(patch: Partial<V>): Promise<boolean>
  readAgain(): void
}

const none: EnvironmentRecords<never> = new Map()

function useEnvironmentValues<V extends Values>(
  settings: EnvironmentSettings<V> | undefined,
  onAnswered?: () => void,
): EnvironmentValuesHere<V> | undefined {
  const list = useContext(EnvironmentsContext)?.source?.environments ?? onlyThis
  const environments = useEnvironments()
  const target = useContext(EnvironmentTarget)
  const [values, setValues] = useState<ReturnType<typeof createEnvironmentValues<V>>>()
  useEffect(() => {
    if (!settings) return
    const next = createEnvironmentValues({ settings, environments: list, onAnswered })
    setValues(next)
    return () => {
      next.close()
      setValues(undefined)
    }
  }, [settings, list, onAnswered])
  const subscribe = useCallback(
    (listener: () => void) => values?.subscribe(listener) ?? (() => {}),
    [values],
  )
  const read = () => values?.records() ?? (none as EnvironmentRecords<V>)
  const records = useSyncExternalStore(subscribe, read, read)
  if (!settings) return undefined
  const nameOf = (id: string) =>
    environments.find((each) => each.id === id)?.name ?? "This environment"
  const several = environments.length > 1
  const unread = unreadIn(records, target)
  const missed = [...records]
    .filter(([id, record]) => record.missed && (target === undefined || id === target))
    .map(([id]) => id)
  return {
    target,
    field(key) {
      if (!values) return { reading: { kind: "loading" }, note: undefined }
      const reading = readField(records, target, key, LOCAL_GATEWAY_ID)
      const missed = missedBy(records, target, key)
      return {
        reading,
        note: several
          ? environmentNote(reading, missed, target, nameOf)
          : missed.length > 0
            ? "Couldn’t save this change."
            : undefined,
      }
    },
    unread:
      unread.length === 0
        ? undefined
        : several
          ? `Couldn’t read this on ${unread.map(nameOf).join(", ")}.`
          : "Couldn’t read this.",
    missed:
      missed.length === 0
        ? undefined
        : several
          ? `${missed.map(nameOf).join(", ")} missed a change.`
          : "Couldn’t save this change.",
    change: (patch) =>
      values
        ? values.change(target === undefined ? [...records.keys()] : [target], patch)
        : Promise.resolve(false),
    readAgain: () => values?.readAgain(),
  }
}

export function useDecisionValues(
  onAnswered: () => void,
): EnvironmentValuesHere<DecisionSettings> | undefined {
  const source = useContext(EnvironmentsContext)?.source
  const here = useContext(DecisionSettingsContext)
  const settings = useMemo(
    () =>
      source
        ? decisionEnvironments((id) => source.gatewaysOf(id).decisionSettings)
        : here && decisionEnvironments(() => here),
    [source, here],
  )
  return useEnvironmentValues(settings, onAnswered)
}

export function useReplyValues(): EnvironmentValuesHere<NessaReplyStyles> | undefined {
  const source = useContext(EnvironmentsContext)?.source
  const here = useReplyStyleGateway()
  const settings = useMemo(
    () =>
      source
        ? replyEnvironments((id) => source.gatewaysOf(id).replyStyle)
        : here && replyEnvironments(() => here),
    [source, here],
  )
  return useEnvironmentValues(settings)
}
