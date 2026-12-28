import type { CloudSources } from "./cloud"
import { lazyCode } from "./lazy/lazy-code"
import {
  gatewayStandings,
  loadedLiveDocs,
  notSavedNote,
  type DocClient,
} from "./live-docs"
import { gatewayAccountKey, pageShown } from "./cloud/adapters/gateway/account-key"
import { copiesWhenUsed } from "./cloud/adapters/gateway/copies-when-used"
import { gatewayUsage } from "./cloud/adapters/gateway/usage"
import {
  cloudChangesMs,
  everySoOften,
  windowReturns,
} from "./cloud/adapters/gateway/follow"
import { publishWhenUsed } from "./publish/adapters/gateway/publish-when-used"
import type { FolderSource } from "./library"
import { readsFrom } from "./workspace/model/gateway-id"
import { foldersWhenUsed } from "./library/adapters/gateway/folders-when-used"
import type { BrowserAgentListener } from "./browser/agent-activity"
import { createBrowserRuntime, type BrowserRuntime } from "./browser/browser-runtime"
import { linkedFoldersGateway } from "./workspace/adapters/gateway/linked-folders-gateway"
import { chatPlaces } from "./workspace/adapters/gateway/chat-places"
import { handovers } from "./workspace/adapters/gateway/handovers"
import { chatIds, chatsStay } from "./workspace/model/chat-place"
import { cloudPlaces } from "./workspace/adapters/gateway/cloud-places"
import { gatewayPairing } from "./devices/adapters/gateway-pairing"
import { awsSetupGateway } from "./devices/adapters/aws-setup-gateway"
import { connectWindow, type WindowClient } from "@nessa/client/internal"
import {
  gatewaySignIn,
  type TerminalSignIn,
} from "../provider-authentication/adapters/gateway-sign-in"
import type { Stage } from "@nessa/client/internal"
import { agent37Gateway, type Agent37Gateway } from "./settings/adapters/agent37-gateway"
import {
  environmentChatSettings,
  registryEnvironments,
} from "./settings/adapters/environment-settings-gateway"
import type { AgentDescriptionsOf } from "./settings/ui/agent-runtimes-provider"
import { describedAgentsByGateway } from "./settings/adapters/described-agents"
import type {
  SettingsEnvironments,
  WorkspaceSettingsGateways,
} from "./settings/ui/environments-provider"
import {
  awayKeysGateway,
  type AwayKeysGateway,
} from "./settings/adapters/away-keys-gateway"
import {
  rentedMachinesGateway,
  type RentedMachinesGateway,
} from "./settings/adapters/rented-machines-gateway"
import type { CookieHelpersSource } from "./settings/adapters/cookie-helpers-source"
import {
  boatGateway,
  openInBrowser,
  type BoatGateway,
} from "./settings/adapters/boat-gateway"
import {
  replyStyleGateway,
  type ReplyStyleGateway,
} from "./settings/adapters/reply-style-gateway"
import { teamsGateway, type TeamsGateway } from "./settings/adapters/teams-gateway"
import {
  enterpriseGateway,
  type EnterpriseGateway,
} from "./settings/enterprise/adapters/enterprise-gateway"
import type { EnterpriseAdmin } from "./settings/enterprise/adapters/enterprise-admin"
import { enterpriseAdminGateway } from "./settings/enterprise/adapters/enterprise-admin-gateway"
import { hostedAdminSignIn } from "./settings/enterprise/adapters/admin-sign-in"
import { windowHostedReturn } from "./devices"
import { usageGateway, type UsageGateway } from "./settings/adapters/usage-gateway"
import {
  lastingGatewayId,
  readCount,
  reachedGateways,
  reachedPorts,
  reachedTogether,
  sharesGateway,
  visitedPorts,
  withReachedGateways,
  type BridgedConnect,
  type ReachedGateways,
  type SharesGateway,
} from "./shares"
import {
  linkedGateway,
  linkedOrganization,
  offerKeeper,
  macClient,
  organizationClient,
  type OrganizationClient,
  type OrgLink,
  type OrgLinkPorts,
} from "./org-link"
import {
  installedAppsGateway,
  type InstalledAppsGateway,
} from "./installed-apps/adapters/installed-apps-gateway"
import {
  appSessions,
  type AppSessions,
  type ConnectApp,
} from "./installed-apps/adapters/app-sessions"
import {
  outsideKeysGateway,
  type OutsideKeysGateway,
} from "./installed-apps/adapters/outside-keys-gateway"
import {
  browserPhoneNotifier,
  devicesGateway,
  waitingPhoneNotices,
  type DevicesGateway,
  type PairingNews,
} from "./devices"
import { openPlaceEvent } from "./workspace/adapters/open-place"
import { gatewayVault, type VaultSource } from "../vault"
import type {
  ClientFollows,
  ClientGroups,
  LiveFeeds,
  CloudBoxCreateResult,
} from "@nessa/client/internal"
import {
  learnAgentsFrom,
  type ReadinessRefreshClient,
} from "../onboarding/adapters/agents"
import type { ClientFiles } from "@nessa/client/internal"
import {
  bindWaitingReviewNotices,
  browserReviewNotifier,
  hostReviewNotices,
  mergedNotices,
  openReviewEvent,
  waitingReviewNotices,
  type HostNotices,
  type WaitingReview,
} from "./workspace/adapters/gateway/review-notices"
import {
  HeldFileReadError,
  monotonicWallClock,
  sha256Digest,
  type HeldFileReader,
} from "../conversation"
import { monotonicElapsed } from "../clock"
import { drawOnCanvas } from "./simulators/adapters/browser/phone-picture"
import { simulatorsWhenUsed } from "./simulators/adapters/when-used"
import type { SimulatorsHere } from "./simulators/ui/simulators-context"
import { machineFoldersWhenUsed } from "./folder-picker/adapters/when-used"
import type { MachineFoldersSource } from "./folder-picker/application/ports"
import { sampleSecretsGateway, secretsGateway, type SecretsGateway } from "./secrets"
import {
  voiceGateway,
  voiceKeyGateway,
  watchedVoiceKey,
  type VoiceGateway,
  type WatchedVoiceKey,
} from "./voice"
import {
  decisionSettingsGateway,
  githubGateway,
  linkedDevicesGateway,
  mcpServersGateway,
  agentRuntimesGateway,
  launchSourcesGateway,
  nativeHooksGateway,
  nessaCloudGateway,
  nessaCloudWebhooksGateway,
  permissionRulesGateway,
  terminalResumeGateway,
  type DecisionSettingsGateway,
  type TerminalResumeGateway,
  type GithubGateway,
  type LinkedDevicesClient,
  type LinkedDevicesGateway,
  type McpServersClient,
  type McpServersGateway,
  type LaunchSourcesClient,
  type AgentRuntimesGateway,
  type LaunchSourcesGateway,
  type NativeHooksGateway,
  type NessaCloudGateway,
  type NessaCloudWebhooksClient,
  type NessaCloudWebhooksGateway,
  type PermissionRulesGateway,
} from "./settings"
import {
  createWidgetRegistry,
  appGateway,
  gatewayApps,
  platformFor,
  readPageContext,
  type DesktopWidgetRegistry,
  type NativeWidgetPlugin,
  type SandboxOrigin,
  type Timers,
  type WidgetPlugin,
} from "./widgets"
import { unreadSubagentSource, type SubagentSource } from "./subagents"
import type { ConnectedFeed } from "./github-issues"
import type { IssuesSource, IssuesTimers } from "./issues/application/ports"
import { issueGateway, type IssueClient } from "./issues/adapters/gateway/issue-gateway"
import type { SampleParts, SampleTimers, SampleWorkspace } from "./sample-workspace"
import { createToasts, type Toasts } from "./toasts"
import {
  createQuestionFlights,
  defaultGatewayTiming,
  gatewaySource,
  measureWorkspace,
  paintedRoom,
  rememberedFilter,
  rememberedPins,
  outputsGateway,
  heldFilesGateway,
  artifactChangeHub,
  type ArtifactFollowClient,
  artifactsGateway,
  createArtifactDrafts,
  draftStoreHere,
  sharingGateway,
  decisionsGateway,
  decisionInsightsGateway,
  type DecisionInsightsClient,
  gatewaysReadIn,
  changesGateway,
  type DecisionSource,
  type DecisionInsightsSource,
  type DecisionsCallSource,
  type ChangesSource,
  channelGateway,
  terminalGateway,
  type TerminalClient,
  createGatewayRegistry,
  createActiveWorkspaceController,
  localStorageActiveWorkspaceStore,
  type ActiveWorkspaceStore,
  type DesktopGatewayRegistry,
  LOCAL_GATEWAY_ID,
  multiGatewaySource,
  routesOf,
  multiTerminalGateway,
  multiChannelGateway,
  remoteGatewayStore,
  type RemoteClientConnector,
  type RemoteGatewayStore,
  windowPublisher,
  windowCommandInbox,
  clientsSeen,
  type WindowCommandClient,
  type GatewayClient,
  type GatewaySource,
  type ImageBytes,
  type WindowPublishClient,
  type WorkspaceDependencies,
  type TerminalSource,
  type WorkspaceSource,
  createSshHosts,
  type SshHostsController,
  failureKey,
  failureNote,
  type SshHostsPorts,
  recordedStateOf,
  type FoundCloudBox,
} from "./workspace"

export interface DesktopDependencies extends WorkspaceDependencies {
  readonly readinessClient: () => ReadinessRefreshClient | undefined
  readonly elapsed: () => number
  readonly widgets: DesktopWidgetRegistry
  readonly mcpServers: McpServersGateway | undefined
  readonly linkedDevices: LinkedDevicesGateway | undefined
  readonly devices: DevicesGateway | undefined
  readonly nativeHooks: NativeHooksGateway | undefined
  readonly cookieHelpers: CookieHelpersSource | undefined
  readonly settingsEnvironments: SettingsEnvironments | undefined
  readonly agentDescriptionsOf: AgentDescriptionsOf | undefined
  readonly launchSources: LaunchSourcesGateway | undefined
  readonly agentRuntimes: AgentRuntimesGateway | undefined
  readonly decisionSettings: DecisionSettingsGateway | undefined
  readonly terminalResume: TerminalResumeGateway | undefined
  readonly permissionRules: PermissionRulesGateway | undefined
  readonly boat: BoatGateway | undefined
  readonly nessaCloud: NessaCloudGateway | undefined
  readonly nessaCloudWebhooks: NessaCloudWebhooksGateway | undefined
  readonly cloud: CloudSources | undefined
  readonly ownCloud: CloudSources | undefined
  readonly libraryFolders: FolderSource | undefined
  readonly replyStyle: ReplyStyleGateway | undefined
  readonly installedApps: InstalledAppsGateway | undefined
  readonly appSessions: AppSessions | undefined
  readonly teams: TeamsGateway | undefined
  readonly usage: UsageGateway | undefined
  readonly enterprise: EnterpriseGateway | undefined
  readonly enterpriseAdmin: EnterpriseAdmin | undefined
  readonly shares: SharesGateway | undefined
  readonly orgLink: OrgLink | undefined
  readonly reached: ReachedGateways<unknown> | undefined
  readonly outsideKeys: OutsideKeysGateway | undefined
  readonly agent37: Agent37Gateway | undefined
  readonly rentedMachines: RentedMachinesGateway | undefined
  readonly awayKeys: AwayKeysGateway | undefined
  readonly github: GithubGateway | undefined
  readonly voice: VoiceGateway | undefined
  readonly secrets: SecretsGateway
  readonly machineFolders?: MachineFoldersSource
  readonly simulators?: SimulatorsHere
  readonly githubFeed: ConnectedFeed | undefined
  readonly voiceKey: WatchedVoiceKey | undefined
  readonly vault: VaultSource | undefined
  readonly heldFiles: HeldFileReader
  readonly subagents: SubagentSource
  readonly decisions: DecisionSource | undefined
  readonly decisionInsights: DecisionInsightsSource | undefined
  readonly decisionsCall: DecisionsCallSource | undefined
  readonly changes: ChangesSource | undefined
  readonly issues: IssuesSource | undefined
  readonly issueTimers: IssuesTimers
  readonly sshHosts: SshHostsController | undefined
  readonly toasts: Toasts
  readonly browserRuntime: BrowserRuntime
}

function foundCloudBox({ cloudBox, credential }: CloudBoxCreateResult): FoundCloudBox {
  const { boxId, name, cloud, url } = cloudBox
  if (url === undefined) throw new TypeError("The gateway gave no address for its box")
  return { boxId, name, cloud, url, credential }
}

export function createDesktopDependencies(
  options: {
    workspace?: WorkspaceSource
    terminalSignIn?: TerminalSignIn
    vault?: VaultSource
    cookieHelpers?: CookieHelpersSource
    sample?: SampleWorkspace
    terminals?: TerminalSource
    issues?: IssuesSource
    gateway?: () => Promise<WindowGatewayClient>
    bridged?: BridgedConnect
    connectApp?: ConnectApp
    stage?: Stage
    now?: () => number
    elapsed?: () => number
    newId?: () => string
    measure?: WorkspaceDependencies["measure"]
    paintedRoom?: WorkspaceDependencies["paintedRoom"]
    overviewFilter?: WorkspaceDependencies["overviewFilter"]
    outputPins?: WorkspaceDependencies["outputPins"]
    outputs?: WorkspaceDependencies["outputs"]
    sharing?: WorkspaceDependencies["sharing"]
    widgets?: readonly NativeWidgetPlugin[]
    apps?: AppsOptions
    reviewNotices?: HostNotices
    paths?: WorkspaceDependencies["paths"]
    openInBrowser?: (url: string) => void
    ownGatewayUrl?: string
    channels?: WorkspaceDependencies["channels"]
    gatewayStore?: RemoteGatewayStore
    activeWorkspaceStore?: ActiveWorkspaceStore
    initialWorkspaceChosen?: boolean
    connectRemote?: RemoteClientConnector
    sshHostOps?: Pick<SshHostsPorts, "forwards" | "run" | "open">
    mockAgents?: boolean
  } = {},
): DesktopDependencies {
  const now = options.now ?? monotonicWallClock()
  const elapsed = options.elapsed ?? monotonicElapsed()
  const after = (ms: number, run: () => void) => {
    const timer = window.setTimeout(run, ms)
    return () => window.clearTimeout(timer)
  }
  const newId = options.newId ?? (() => crypto.randomUUID())
  const { apps, gateway } = options
  const samples =
    options.workspace === undefined && gateway === undefined
      ? sampleParts(options.sample, { now, elapsed, after })
      : undefined
  const subagents = samples?.subagents ?? unreadSubagentSource()
  const artifactChangesHere = artifactChangeHub({
    clientOf: async (gatewayId) => (await clientOf(gatewayId)) as WindowGatewayClient,
    after,
    retryMs: defaultGatewayTiming.retryMs,
  })
  const widgets = widgetRegistry(options.widgets, samples, apps)
  const source =
    options.workspace === undefined && gateway
      ? gatewayWorkspace(gateway, { now, after }, widgets, apps, options.reviewNotices)
      : undefined
  if (source)
    learnAgentsFrom(
      (listener) => source.followClient(listener),
      (listener) => source.followListings(listener),
      after,
    )
  let readinessClient: WindowGatewayClient | undefined
  if (source)
    source.followClient((client) => {
      readinessClient = client
    })
  const terminalSignIn =
    options.terminalSignIn && gatewaySignIn(() => readinessClient, options.terminalSignIn)
  const localChannels = source
    ? channelGateway({
        connected: () => source.connected(),
        agents: () => source.agents(),
      })
    : undefined
  const localTerminals = source
    ? terminalGateway({
        connected: () => source.connected(),
        followClient: source.followClient,
        newId,
      })
    : undefined
  const gatewayRegistry =
    source && localChannels && localTerminals
      ? createGatewayRegistry({
          local: {
            label: "This Mac",
            url: "local",
            workspace: source,
            terminals: localTerminals,
            channels: localChannels,
            identity: async () => (await source.connected()).productSession?.gatewayId,
          },
          store: options.gatewayStore ?? remoteGatewayStore(),
          now,
          after,
          newId,
          imageBytes: {
            bytes: async (url) => (await fetch(url)).blob(),
            digest: sha256Digest,
          },
          connectRemote: options.connectRemote,
          cloudBoxes: {
            ensure: async (cloud) =>
              foundCloudBox(
                await (await source.connected()).machines.ensureBox({ cloud }),
              ),
            tryAgain: async ({ boxId, name, cloud }) =>
              foundCloudBox(
                await (
                  await source.connected()
                ).machines.createBox({ boxId, name, cloud }),
              ),
            list: async () => (await source.connected()).machines.listBoxes(),
            takeOffTheList: async (boxId) => {
              const client = await source.connected()
              await client.machines.removeBox({ boxId })
            },
            wake: async (boxId) => {
              const client = await source.connected()
              const woken = await client.machines.wakeBox({ boxId })
              return { url: woken.url }
            },
            state: async (boxId) => {
              const client = await source.connected()
              const { items: boxes } = await client.machines.listBoxes()
              const box = boxes.find((each) => each.boxId === boxId)
              return box && recordedStateOf(box.state)
            },
            sleep: async (boxId) => {
              const client = await source.connected()
              await client.machines.sleepBox({ boxId })
            },
            delete: async (boxId) => {
              const client = await source.connected()
              await client.machines.deleteBox({ boxId })
            },
          },
        })
      : undefined
  const activeWorkspace = gatewayRegistry
    ? createActiveWorkspaceController({
        registry: gatewayRegistry,
        store: options.activeWorkspaceStore ?? localStorageActiveWorkspaceStore(),
        initialChosen: options.initialWorkspaceChosen,
      })
    : undefined
  const activeGatewayId = () =>
    activeWorkspace?.snapshot().activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const activeWorkspaceClient = async (): Promise<WindowGatewayClient> => {
    if (!source) throw new Error("No gateway connected.")
    return (await clientOf(activeGatewayId())) as WindowGatewayClient
  }
  const toasts = createToasts({ now, after })
  const sshHosts =
    source && gatewayRegistry && options.sshHostOps
      ? createSshHosts({
          ...options.sshHostOps,
          registrations: async () =>
            (await (await source.connected()).machines.listRemoteGateways()).items,
          onRegistrationsChanged: (changed) => {
            let offEvent = () => {}
            let offState = () => {}
            let seen = false
            const stop = source.followClient((client) => {
              offEvent()
              offState()
              offEvent = client.on("remoteGateways.listChanged", () => changed())
              offState = client.onConnectionStateChange((state) => {
                if (state.status === "connected") changed()
              })
              if (seen) changed()
              seen = true
            })
            return () => {
              stop()
              offEvent()
              offState()
            }
          },
          credential: async (id) =>
            (
              await (
                await source.connected()
              ).machines.getRemoteGatewayCredential({ remoteGatewayId: id })
            ).credential,
          appVersion: async () => (await source.connected()).productSession?.buildVersion,
          registry: {
            syncSshHosts: (hosts) => gatewayRegistry.syncSshHosts?.(hosts),
            subscribe: (listener) => gatewayRegistry.subscribe(listener),
          },
          warn: (message) => console.warn(message),
          failed: (failure) => toasts.raise(failureNote(failure)),
          succeeded: (alias, action) => toasts.resolve(failureKey(alias, action)),
        })
      : undefined
  const orgLink =
    source && gatewayRegistry
      ? windowOrgLink(source, gatewayRegistry, now, newId)
      : undefined
  const reached =
    source && gatewayRegistry && orgLink
      ? windowReached(source, orgLink.ports, options.bridged, {
          now,
          after,
          newId,
        })
      : undefined
  const reachedClient = (gatewayId: string) =>
    reached
      ?.entries()
      .find((entry) => entry.gatewayId === gatewayId)
      ?.source.connected()
  const remoteClient = gatewayRegistry
    ? async (gatewayId: string) =>
        ((await reachedClient(gatewayId)) as
          Awaited<ReturnType<DesktopGatewayRegistry["remoteClient"]>> | undefined) ??
        gatewayRegistry.remoteClient(gatewayId)
    : undefined
  const clientOf = async (gatewayId: string) => {
    if (gatewayId === LOCAL_GATEWAY_ID && source) return source.connected()
    if (gatewayId !== LOCAL_GATEWAY_ID && remoteClient) return remoteClient(gatewayId)
    throw new Error("This gateway is not connected.")
  }
  const callsAt = async (gatewayId: string) =>
    (await clientOf(gatewayId)) as WindowGatewayClient
  const moves =
    source && gatewayRegistry
      ? chatPlaces({
          connected: () => source.connected(),
          after,
          onAttention: (run) => {
            window.addEventListener("focus", run)
            return () => window.removeEventListener("focus", run)
          },
        })
      : undefined
  const handedOver = source
    ? handovers({
        connected: () => source.connected(),
        after,
        onAttention: (run) => {
          const stop = pageShown(document)(run)
          window.addEventListener("focus", run)
          return () => {
            stop()
            window.removeEventListener("focus", run)
          }
        },
        isVisible: () => document.visibilityState === "visible",
      })
    : undefined
  const chats =
    gatewayRegistry && moves
      ? chatIds(routesOf(gatewayRegistry, moves), moves.subscribe)
      : chatsStay
  const workspace =
    options.workspace ??
    (gatewayRegistry
      ? multiGatewaySource(
          reached ? withReachedGateways(gatewayRegistry, reached) : gatewayRegistry,
          moves,
          handedOver,
        )
      : undefined) ??
    source ??
    samples?.source ??
    unreachable("a window with no workspace, gateway or sample")
  const browserRuntime = createBrowserRuntime()
  const windowClients = source ? clientsSeen(() => source.connected()) : undefined
  if (windowClients)
    browserRuntime.agentTabs.follow(
      windowClients.follow,
      (client, handler) =>
        (client as unknown as BrowserAgentListener).on(
          "window.agentTabsChanged",
          handler,
        ),
      (client, handler) =>
        (client as unknown as BrowserAgentListener).onConnectionStateChange(handler),
    )
  const publisher = windowClients
    ? windowPublisher({
        connected: windowClients.connected,
        after,
        retryMs: defaultGatewayTiming.retryMs,
      })
    : undefined
  const linkedDevices = source
    ? linkedDevicesGateway({ connected: () => source.connected(), after })
    : undefined
  const devices =
    source && linkedDevices
      ? devicesGateway({
          connected: () => source.connected(),
          pairing: linkedDevices,
          followClient: (listener) => source.followClient(listener),
          gatewayPairing: gatewayPairing({
            connected: () => source.connected(),
            stage: options.stage ?? "prod",
            connect: connectWindow,
            newId,
            after,
          }),
          awsSetup: awsSetupGateway({
            connected: () => source.connected(),
            timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
            openInBrowser: options.openInBrowser ?? openInBrowser(false),
          }),
        })
      : undefined
  if (devices && !options.reviewNotices)
    devices.onWaiting(
      waitingPhoneNotices(
        browserPhoneNotifier(() => window.dispatchEvent(openPlaceEvent("devices"))),
      ),
    )
  const sampleArtifacts = samples?.artifacts
  const heldFiles: HeldFileReader = source
    ? heldFilesGateway(async (gatewayId) => {
        if (gatewayId === LOCAL_GATEWAY_ID) return (await source.connected()).files
        const guest = reachedClient(gatewayId)
        if (guest) return (await guest).files
        if (!gatewayRegistry) throw new HeldFileReadError("unavailable")
        return gatewayRegistry.remoteFiles(gatewayId)
      }, chats)
    : async (_holder, file) => {
        const text = sampleArtifacts?.bytes(file.digest)
        if (text === undefined) throw new HeldFileReadError("not-held")
        return new Blob([text], { type: file.mediaType })
      }
  const artifacts = source
    ? artifactsGateway(
        async (gatewayId) => (await clientOf(gatewayId)) as WindowGatewayClient,
        (ms) => new Promise((resolve) => after(ms, resolve)),
      )
    : sampleArtifacts
  const publish =
    source && artifacts
      ? publishWhenUsed(async () => {
          const { gatewayPublish } =
            await import("./publish/adapters/gateway/gateway-publish")
          return gatewayPublish({
            clientOf: callsAt,
            library: artifacts.library,
            chats: workspace,
            now,
            changes: [windowReturns(window), everySoOften(after, cloudChangesMs)],
          })
        })
      : undefined
  const artifactDrafts = artifacts
    ? createArtifactDrafts({
        store: draftStoreHere(),
        source: artifacts,
        heldFiles,
        newRequestId: newId,
        after,
      })
    : undefined
  const docGateways = {
    lasting: lastingGatewayId,
    current: (name: string) =>
      name === LOCAL_GATEWAY_ID
        ? name
        : [...(reached?.entries() ?? []), ...(gatewayRegistry?.list() ?? [])].find(
            ({ gatewayId }) => lastingGatewayId(gatewayId) === name,
          )?.gatewayId,
    ...gatewayStandings({
      local: LOCAL_GATEWAY_ID,
      registry: gatewayRegistry ?? { list: () => [], subscribe: () => () => {} },
      ...(sshHosts ? { sshHosts } : {}),
    }),
  }
  const liveDocs = source
    ? loadedLiveDocs(async () =>
        (await liveDocsCode.request()).windowLiveDocs({
          client: async (gatewayId) => (await clientOf(gatewayId)) as WindowGatewayClient,
          gateways: docGateways,
          after,
          now,
          retryMs: defaultGatewayTiming.retryMs,
          notSaved: (lost) =>
            new Promise<void>((seen) =>
              toasts.raise({ ...notSavedNote("", lost), seen }),
            ),
        }),
      )
    : samples?.liveDocs
  const installedApps = source
    ? installedAppsGateway(() => source.connected())
    : samples?.installedApps
  const gatewayInsights = decisionInsightsGateway({
    connected: async (gatewayId) => (await clientOf(gatewayId)) as WindowGatewayClient,
    activeWorkspaceId: () =>
      activeWorkspace?.snapshot().activeWorkspaceId ?? LOCAL_GATEWAY_ID,
    workspaceGatewayIds:
      gatewayRegistry && activeWorkspace
        ? () =>
            gatewaysReadIn(
              activeWorkspace.snapshot().activeWorkspaceId,
              gatewayRegistry.list(),
              new Set(gatewayRegistry.organizations().map((org) => org.gatewayId)),
            )
        : undefined,
    subscribeWorkspace: activeWorkspace
      ? (listener) => activeWorkspace.subscribe(() => listener())
      : undefined,
    subscribeChanges: (listener) => workspace.subscribe(listener),
    chats,
  })
  const settingsGateways = (
    connected: () => Promise<WindowGatewayClient>,
    gatewayId: () => string,
  ): WorkspaceSettingsGateways => {
    const open = options.openInBrowser ?? openInBrowser(false)
    const calls = connected
    return {
      mcpServers: mcpServersGateway({ connected, after }),
      agentRuntimes: agentRuntimesGateway({ connected: calls }),
      decisionSettings: decisionSettingsGateway(gatewayInsights.helperOn(gatewayId)),
      boat: boatGateway(calls, open),
      nessaCloud: nessaCloudGateway(calls, open, undefined, () => {
        const isHere = gatewayId() === LOCAL_GATEWAY_ID
        return (status) => {
          if (isHere) handedOver?.asks.signedInAs(status)
        }
      }),
      cloud: {
        usage: gatewayUsage({ connected: calls, changes: [windowReturns(window)] }),
        accountKey: gatewayAccountKey({
          connected: calls,
          returns: [windowReturns(window), pageShown(document)],
          visible: () => document.visibilityState === "visible",
          after,
        }),
        copies: copiesWhenUsed(async () => {
          const { gatewayCopies } = await import("./cloud/adapters/gateway/copies")
          return gatewayCopies({
            connected: calls,
            clientOf: callsAt,
            changes: [windowReturns(window)],
            after,
          })
        }),
        vaultHere: () => gatewayId() === LOCAL_GATEWAY_ID,
      },
      nessaCloudWebhooks: nessaCloudWebhooksGateway(connected),
      replyStyle: replyStyleGateway(calls),
      teams: teamsGateway({ connected: calls, newId }),
      usage: usageGateway({ connected: calls, newId }),
      enterprise: enterpriseGateway({ connected: calls }),
      enterpriseAdmin: enterpriseAdminGateway({
        connected: calls,
        signIn: hostedAdminSignIn({
          gatewayUrl: () => {
            const id = gatewayId()
            const known = gatewayRegistry?.list().find((each) => each.gatewayId === id)
            return known?.isLocal ? options.ownGatewayUrl : known?.url
          },
          now,
          hostedReturn: windowHostedReturn,
          openInBrowser: open,
        }),
      }),
      agent37: agent37Gateway(calls),
      rentedMachines: rentedMachinesGateway(calls),
      awayKeys: awayKeysGateway(calls),
      github: githubGateway({ connected: calls }),
    }
  }
  const settingsGatewaysById = new Map<string, WorkspaceSettingsGateways>()
  const settingsGatewaysOf = (id: string): WorkspaceSettingsGateways => {
    const held = settingsGatewaysById.get(id)
    if (held) return held
    const made = settingsGateways(
      async () => (await clientOf(id)) as WindowGatewayClient,
      () => id,
    )
    settingsGatewaysById.set(id, made)
    return made
  }
  const environments = gatewayRegistry && registryEnvironments(gatewayRegistry)
  const agentDescriptionsOf =
    gatewayRegistry && describedAgentsByGateway(gatewayRegistry, after)
  const settingsEnvironments: SettingsEnvironments | undefined = environments && {
    descriptionsOf: agentDescriptionsOf,
    environments,
    gatewaysOf: settingsGatewaysOf,
    chat: environmentChatSettings(environments, settingsGatewaysOf),
  }
  const activeGateways = source
    ? settingsGateways(activeWorkspaceClient, activeGatewayId)
    : noSettingsGateways
  return {
    workspace,
    ...(artifacts ? { artifacts } : {}),
    ...activeGateways,
    ownCloud: source ? settingsGatewaysOf(LOCAL_GATEWAY_ID).cloud : samples?.cloud,
    settingsEnvironments,
    agentDescriptionsOf,
    ...(source
      ? { artifactChanges: artifactChangesHere }
      : sampleArtifacts
        ? { artifactChanges: sampleArtifacts }
        : {}),
    ...(artifactDrafts ? { artifactDrafts } : {}),
    ...(liveDocs ? { liveDocs } : {}),
    ...(apps?.sandbox ? { pageSandbox: apps.sandbox } : {}),
    gatewayRegistry,
    activeWorkspace,
    readinessClient: () => readinessClient,
    signInToProvider: terminalSignIn?.signIn,
    providerLoginAvailable: terminalSignIn?.available,
    linkedDevices,
    devices,
    nativeHooks: source
      ? nativeHooksGateway({ connected: () => source.connected() })
      : undefined,
    cookieHelpers: options.cookieHelpers,
    launchSources:
      source && options.mockAgents !== false
        ? launchSourcesGateway({ connected: () => source.connected() })
        : undefined,
    terminalResume: source
      ? terminalResumeGateway({ connected: () => source.connected() })
      : undefined,
    permissionRules: source
      ? permissionRulesGateway({ connected: () => source.connected(), newId })
      : undefined,
    vault: options.vault ?? (source ? gatewayVault(() => source.connected()) : undefined),
    linkedFolders: source
      ? linkedFoldersGateway({ connected: () => source.connected() })
      : samples?.moves?.linkedFolders,
    chatPlaces: moves ?? samples?.moves?.chatPlaces,
    handovers: handedOver ?? samples?.handovers,
    cloudPlaces:
      source && gatewayRegistry
        ? cloudPlaces({
            connected: () => source.connected(),
            registry: gatewayRegistry,
            open: options.openInBrowser ?? openInBrowser(false),
            after,
            now,
          })
        : samples?.moves?.cloudPlaces,
    installedApps,
    appSessions:
      installedApps && options.connectApp
        ? appSessions({
            gateway: installedApps,
            connect: options.connectApp,
            requestId: newId,
          })
        : undefined,
    shares: source
      ? sharesGateway({
          connected: () => source.connected(),
          chats: source,
          ...(orgLink && { linked: () => linkedOrganization(orgLink.ports) }),
          changed: () => orgLink?.keeper.ask(),
        })
      : undefined,
    orgLink,
    reached,
    outsideKeys: source ? outsideKeysGateway(() => source.connected()) : undefined,
    githubFeed: source ? () => source.connected() : undefined,
    voice: source ? voiceGateway(() => source.connected()) : undefined,
    machineFolders: source
      ? machineFoldersWhenUsed(async () =>
          (
            await import("./folder-picker/adapters/gateway/machine-folders")
          ).gatewayMachineFolders(callsAt, newId),
        )
      : samples?.machineFolders,
    simulators: source
      ? {
          source: simulatorsWhenUsed(async () =>
            (await import("./simulators/adapters/gateway/simulators")).gatewaySimulators(
              () => callsAt(LOCAL_GATEWAY_ID),
              newId,
            ),
          ),
          draw: drawOnCanvas,
        }
      : samples && { source: samples.simulators, draw: drawOnCanvas },
    secrets: source ? secretsGateway(() => source.connected()) : sampleSecretsGateway(),
    voiceKey: source
      ? watchedVoiceKey(voiceKeyGateway(() => source.connected()))
      : undefined,
    sharing: source
      ? sharingGateway({ connected: () => source.connected() })
      : (samples?.sharing ?? options.sharing),
    channels: gatewayRegistry
      ? multiChannelGateway(gatewayRegistry)
      : (samples?.channels ?? options.channels),
    paths: options.paths,
    terminals: gatewayRegistry
      ? multiTerminalGateway(gatewayRegistry, chats)
      : (samples?.terminals ?? options.terminals),
    windowPublisher: publisher,
    windowCommands:
      windowClients && publisher
        ? windowCommandInbox({ clients: windowClients.follow, publisher })
        : undefined,
    now,
    elapsed,
    newId,
    measure: options.measure ?? (() => measureWorkspace(document)),
    paintedRoom: options.paintedRoom ?? (options.measure ? undefined : paintedRoom),
    overviewFilter: options.overviewFilter ?? rememberedFilter(),
    outputPins: options.outputPins ?? rememberedPins(),
    questionFlights: createQuestionFlights(),
    widgets,
    subagents,
    issueTimers: { now, after },
    sshHosts,
    toasts,
    browserRuntime,
    issues:
      options.issues ??
      (source
        ? {
            gateway: (gatewayId, owner) =>
              gatewayId === LOCAL_GATEWAY_ID || remoteClient
                ? issueGateway(
                    async () => (await clientOf(gatewayId)) as WindowGatewayClient,
                    gatewayId,
                    owner,
                  )
                : undefined,
            ...(apps ? { pages: appPorts(apps, after) } : {}),
          }
        : samples?.issues),
    decisions: source
      ? decisionsGateway({
          connected: callsAt,
          chats,
        })
      : samples?.decisions,
    decisionInsights: source ? gatewayInsights : samples?.decisionInsights,
    decisionsCall: source ? undefined : samples?.decisionsCall,
    cloud: publish
      ? {
          ...activeGateways.cloud,
          publish,
          on: (gatewayId) => settingsGatewaysOf(gatewayId).cloud,
        }
      : samples?.cloud,
    libraryFolders:
      source && artifacts
        ? foldersWhenUsed(async () => {
            const { gatewayFolders } = await import("./library/adapters/gateway/folders")
            return gatewayFolders({
              gatewayIds: () => [
                LOCAL_GATEWAY_ID,
                ...(gatewayRegistry?.list() ?? [])
                  .filter(
                    (gateway) =>
                      gateway.gatewayId !== LOCAL_GATEWAY_ID && readsFrom(gateway),
                  )
                  .map((gateway) => gateway.gatewayId),
              ],
              clientOf: callsAt,
              newest: artifacts.newest,
              changes: [windowReturns(window)],
              after,
            })
          })
        : samples?.libraryFolders,
    outputs:
      options.outputs ??
      (source
        ? outputsGateway({
            connected: callsAt,
            newId,
          })
        : undefined),
    changes: source ? changesGateway(callsAt, chats) : samples?.changes,
    heldFiles,
  }
}

const liveDocsCode = lazyCode(
  "Live documents",
  () => import("./live-docs/adapters/window-live-docs"),
)

const noSettingsGateways: Record<keyof WorkspaceSettingsGateways, undefined> = {
  mcpServers: undefined,
  agentRuntimes: undefined,
  decisionSettings: undefined,
  boat: undefined,
  nessaCloud: undefined,
  cloud: undefined,
  nessaCloudWebhooks: undefined,
  replyStyle: undefined,
  teams: undefined,
  usage: undefined,
  enterprise: undefined,
  enterpriseAdmin: undefined,
  agent37: undefined,
  rentedMachines: undefined,
  awayKeys: undefined,
  github: undefined,
}

type SignedInPorts = OrgLinkPorts<
  OrganizationClient & { readonly source: WindowClient }
> & { readonly signIns: () => readonly string[] }

function windowOrgLink(
  source: GatewaySource<WindowGatewayClient>,
  registry: DesktopGatewayRegistry,
  now: () => number,
  newId: () => string,
): OrgLink & { readonly ports: SignedInPorts } {
  const ports: SignedInPorts = {
    mac: async () => macClient(await source.connected()),
    organizations: () =>
      registry
        .organizations()
        .filter((each) => each.status === "connected")
        .map(({ gatewayId, label }) => ({ gatewayId, label })),
    signIns: () =>
      registry
        .organizations()
        .filter((each) => each.status === "connected")
        .map(({ gatewayId, updatedAtMs }) => `${gatewayId}#${updatedAtMs}`),
    organizationWaiting: (gatewayId) =>
      registry
        .organizations()
        .some(
          (each) =>
            each.gatewayId === gatewayId &&
            !["connected", "auth-refused", "refused"].includes(each.status),
        ),
    organization: async (gatewayId) =>
      organizationClient(
        (await registry.remoteClient(gatewayId)) as unknown as WindowClient,
      ),
    onOrganizations: (listener) => registry.subscribe(() => listener()),
    macName: async () =>
      (await (await source.connected()).machines.getOverview()).hub?.hostname ?? "",
    now,
    newId,
  }
  return { ports, keeper: offerKeeper(ports) }
}

function windowReached(
  source: GatewaySource<WindowGatewayClient>,
  ports: SignedInPorts,
  bridged: BridgedConnect | undefined,
  parts: {
    now: () => number
    after: Timers["after"]
    newId: () => string
  },
): ReachedGateways<GatewaySource<WindowClient>> {
  const mac = async () => (await source.connected()) as unknown as WindowClient
  const connectedIds = () => ports.organizations().map(({ gatewayId }) => gatewayId)
  const window = {
    onGateways: ports.onOrganizations,
    organizationIds: ports.signIns,
    onClient: source.followClient,
    source: (_: string, connect: () => Promise<WindowClient>) =>
      gatewaySource<WindowClient>({
        connect,
        clock: { now: parts.now, after: parts.after },
        listed: false,
      }),
    newId: parts.newId,
  }
  const count = readCount()
  const visited = reachedGateways(
    visitedPorts({
      ...window,
      homes: async (last) => {
        const connected = connectedIds()
        const found = await Promise.all(
          [LOCAL_GATEWAY_ID, ...connected].map(async (gatewayId) => {
            const client =
              gatewayId === LOCAL_GATEWAY_ID
                ? mac()
                : ports.organization(gatewayId).then(({ source }) => source)
            return { gatewayId, client: await client.catch(() => undefined) }
          }),
        )
        const homes = found.flatMap(({ gatewayId, client }) =>
          client === undefined ? [] : [{ gatewayId, client }],
        )
        const reached = new Set(homes.map(({ gatewayId }) => gatewayId))
        const away = last.filter(
          (gatewayId) =>
            !reached.has(gatewayId) &&
            (gatewayId === LOCAL_GATEWAY_ID ||
              connected.includes(gatewayId) ||
              ports.organizationWaiting(gatewayId)),
        )
        return { homes, away }
      },
    }),
    count,
  )
  if (!bridged) return visited
  const bridges = reachedGateways(
    reachedPorts({
      ...window,
      organization: async (last) => {
        const found = await linkedGateway(ports, last)
        if (typeof found === "string") return found
        return {
          gatewayId: found.gatewayId,
          organizationId: found.organizationId,
          client: found.organization.source,
        }
      },
      mac,
      bridged,
    }),
    count,
  )
  return reachedTogether([bridges, visited], count)
}

type WindowGatewayClient = ClientGroups &
  Omit<ClientFollows, "sessions"> & {
    readonly sessions: Pick<ClientFollows["sessions"], "followView" | "followList">
    readonly sessionUrl?: string
    readonly productSession?: {
      readonly gatewayId: string
      readonly buildVersion?: string
    }
  } & GatewayClient &
  PairingNews &
  DocClient &
  McpServersClient &
  NessaCloudWebhooksClient &
  LinkedDevicesClient &
  LaunchSourcesClient &
  WindowPublishClient &
  WindowCommandClient &
  TerminalClient &
  IssueClient &
  ArtifactFollowClient &
  Required<Pick<DecisionInsightsClient, "on">> & {
    readonly files: ClientFiles
    on(
      event: "remoteGateways.listChanged",
      handler: (payload: import("@nessa/client/internal").RemoteGatewaysChanged) => void,
    ): () => void
    readonly live: LiveFeeds
  }

function reviewWaiting(host: HostNotices | undefined): {
  reviews: (reviews: readonly WaitingReview[]) => void
  asks: (asks: readonly WaitingReview[]) => void
} {
  const notices = host
    ? hostReviewNotices(host)
    : waitingReviewNotices(
        browserReviewNotifier((conversationId) => {
          window.dispatchEvent(openReviewEvent(conversationId))
        }),
      )
  bindWaitingReviewNotices(notices.showWaiting)
  return mergedNotices(notices.apply)
}

function gatewayWorkspace(
  connect: () => Promise<WindowGatewayClient>,
  clock: { now: () => number; after: Timers["after"] },
  registry: DesktopWidgetRegistry,
  apps: AppsOptions | undefined,
  reviewNotices: HostNotices | undefined,
): GatewaySource<WindowGatewayClient> {
  const waiting = reviewWaiting(reviewNotices)
  const onReviewWaiting = waiting.reviews
  const onAsksWaiting = waiting.asks
  const imageBytes: ImageBytes = {
    bytes: async (url) => (await fetch(url)).blob(),
    digest: sha256Digest,
  }
  if (!apps)
    return gatewaySource({
      connect,
      clock,
      onReviewWaiting,
      onAsksWaiting,
      imageBytes,
    })
  const source: GatewaySource<WindowGatewayClient> = gatewaySource({
    connect,
    clock,
    onReviewWaiting,
    onAsksWaiting,
    imageBytes,
    apps: gatewayApps({
      registry,
      gateway: appGateway(
        () => source.connected(),
        (conversationId, act) => source.appCall(conversationId, act),
      ),
      ports: appPorts(apps, clock.after),
    }),
  })
  return source
}

interface AppsOptions {
  readonly sandbox: SandboxOrigin | undefined
  readonly platform: ReturnType<typeof platformFor>
}

function appPorts(apps: AppsOptions, after: Timers["after"]) {
  return {
    timers: { after },
    newId: () => crypto.randomUUID(),
    ...(apps.sandbox ? { sandbox: apps.sandbox } : {}),
    hostInfo: { name: "Nessa", version: "desktop" },
    page: () => readPageContext(document, apps.platform),
  }
}

function widgetRegistry(
  natives: readonly NativeWidgetPlugin[] | undefined,
  samples: SampleParts | undefined,
  apps: AppsOptions | undefined,
): DesktopWidgetRegistry {
  const registry = createWidgetRegistry<WidgetPlugin>(natives ?? samples?.widgets ?? [])
  if (samples && apps)
    registry.register(
      samples.fixtureApp({
        sandbox: apps.sandbox,
        page: () => readPageContext(document, apps.platform),
      }),
    )
  return registry
}

function sampleParts(
  sample: SampleWorkspace | undefined,
  timers: SampleTimers,
): SampleParts {
  if (!sample)
    throw new Error(
      "A window with neither a workspace nor a gateway runs on the sample workspace: pass `sample`.",
    )
  return sample(timers)
}

function unreachable(what: string): never {
  throw new Error(`Unreachable: ${what}`)
}
