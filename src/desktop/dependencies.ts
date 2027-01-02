import { chatFactsSource, ChatFactsReads } from "./chat-card"
import type { CloudSources } from "./cloud"
import { lazyCode } from "./lazy/lazy-code"
import { cachedLoad, lazyAsyncGateway, lazySubscription } from "./lazy/lazy-gateway"
import {
  AWS_SETUP_POLL_MS,
  AWS_SIGN_IN_OPENING_POLL_MS,
  AWS_SIGN_IN_POLL_MS,
} from "./devices/adapters/aws-setup-defaults"
import {
  BOAT_POLL_MS,
  GITHUB_POLL_MS,
  LINKED_DEVICES_POLL_MS,
  LINKED_DEVICES_SWITCH_WAIT_MS,
  MCP_SERVERS_LIMITS,
  NESSA_CLOUD_POLL_MS,
} from "./settings/adapters/gateway-defaults"
import { CHANNEL_GATEWAY_ISSUE_SOURCES } from "./workspace/adapters/gateway/channel-gateway-defaults"
import {
  gatewayStandings,
  loadedLiveDocs,
  notSavedNote,
  type BinaryWsEndpoint,
  type DocClient,
} from "./live-docs"
import { gatewayCloudDevices } from "./cloud/adapters/gateway/cloud-devices"
import { copiesWhenUsed } from "./cloud/adapters/gateway/copies-when-used"
import { gatewayUsage } from "./cloud/adapters/gateway/usage"
import {
  announcement,
  cloudChangesMs,
  cloudDevicesMs,
  everySoOften,
  pageShown,
  windowReturns,
} from "./cloud/adapters/gateway/follow"
import { publishWhenUsed } from "./publish/adapters/gateway/publish-when-used"
import type { Hearing } from "./dictation"
import type { FolderSource } from "./library"
import { readsFrom } from "./workspace/model/gateway-id"
import { foldersWhenUsed } from "./library/adapters/gateway/folders-when-used"
import type { BrowserAgentFollowClient } from "./browser/agent-activity"
import { listenHistory, listHistory } from "./browser/browser-everyday"
import { windowBookmarksStore } from "./browser/adapters/window-bookmarks"
import { pageTeller, type BrowserPagesClient } from "./browser/page-teller"
import {
  followedGateways,
  gatewayReminders,
  sampleReminders,
  windowReminders,
  type RemindersClient,
  type RemindersStore,
} from "./reminders"
import { createBrowserRuntime, type BrowserRuntime } from "./browser/browser-runtime"
import { chatPlaces } from "./workspace/adapters/gateway/chat-places"
import { handovers } from "./workspace/adapters/gateway/handovers"
import { chatIds, chatsStay } from "./workspace/model/chat-place"
import { cloudPlaces } from "./workspace/adapters/gateway/cloud-places"
import type {
  AwsSetupGateway,
  AwsSignInGateway,
} from "./devices/adapters/aws-setup-gateway"
import type { GatewayPairing } from "./devices/adapters/gateway-pairing"
import type {
  LinkedFolders,
  PublishedOutputs,
  SharingSource,
} from "./workspace/application/ports"
import { emptyHelperQueue } from "./workspace/model/decision-insights"
import { connectWindow, type WindowClient } from "@nessa/client/internal"
import {
  gatewaySignIn,
  type TerminalSignIn,
} from "../provider-authentication/adapters/gateway-sign-in"
import type { Stage } from "@nessa/client/internal"
import type { Agent37Gateway } from "./settings/adapters/agent37-gateway"
import {
  environmentChatSettings,
  registryEnvironments,
} from "./settings/adapters/environment-settings-gateway"
import type { AgentDescriptionsOf } from "./settings/ui/agent-runtimes-provider"
import { describedAgentsByGateway } from "./settings/adapters/described-agents"
import type {
  SettingsEnvironments,
  WorkspaceSettingsGateways,
  EnvironmentGateways,
  WorktreesOf,
} from "./settings/ui/environments-provider"
import type { AwayKeysGateway } from "./settings/adapters/away-keys-gateway"
import type { RentedMachinesGateway } from "./settings/adapters/rented-machines-gateway"
import type { CookieHelpersSource } from "./settings/adapters/cookie-helpers-source"
import { openInBrowser, type BoatGateway } from "./settings/adapters/boat-gateway"
import type { DefinitionsGateway } from "./settings/definitions/application/ports"
import type { ReplyStyleGateway } from "./settings/adapters/reply-style-gateway"
import type { WorktreeSettingsGateway } from "./settings/adapters/worktree-settings-gateway"
import type { TeamsGateway } from "./settings/adapters/teams-gateway"
import type { EnterpriseGateway } from "./settings/enterprise/adapters/enterprise-gateway"
import type { EnterpriseAdmin } from "./settings/enterprise/adapters/enterprise-admin"
import { windowHostedReturn } from "./devices"
import type { UsageGateway } from "./settings/adapters/usage-gateway"
import {
  isReachedGatewayId,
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
import type { InstalledAppsGateway } from "./installed-apps/adapters/installed-apps-gateway"
import {
  appSessions,
  type AppSessions,
  type ConnectApp,
} from "./installed-apps/adapters/app-sessions"
import type { OutsideKeysGateway } from "./installed-apps/adapters/outside-keys-gateway"
import {
  browserPhoneNotifier,
  devicesGateway,
  waitingPhoneNotices,
  type DevicesGateway,
  type PairingNews,
} from "./devices"
import { openPlace } from "./workspace/adapters/open-place"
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
  type NoticeSources,
  openReview,
  waitingReviewNotices,
  type HostNotices,
} from "./workspace/adapters/gateway/review-notices"
import {
  HeldFileReadError,
  monotonicWallClock,
  sha256Digest,
  type HeldFileReader,
  type PageReader,
  createPullChecks,
  readPull,
  textMessagesThrough,
  type TextMessages,
  type ReadsPullChecks,
} from "../conversation"
import { monotonicElapsed } from "../clock"
import { drawOnCanvas } from "./simulators/adapters/browser/phone-picture"
import type { ServicesSource } from "./services/application/ports"
import type { ToolsSource } from "./tools/application/ports"
import { toolChoices, type ToolChoices } from "./tools/application/tool-choices"
import type { DatabasesSource } from "./databases/application/ports"
import type { RequestsSource } from "./requests/application/ports"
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
import type {
  DecisionSettingsGateway,
  TerminalResumeGateway,
  GithubGateway,
  LinkedDevicesClient,
  LinkedDevicesGateway,
  McpServersClient,
  McpServersGateway,
  LaunchSourcesClient,
  AgentRuntimesGateway,
  LaunchSourcesGateway,
  NativeHooksGateway,
  NessaCloudGateway,
  NessaCloudWebhooksClient,
  NessaCloudWebhooksGateway,
  PermissionRulesGateway,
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
import { keptTabsStorage } from "./issues/adapters/storage/kept-tabs"
import type { SampleParts, SampleTimers, SampleWorkspace } from "./sample-workspace"
import { createToasts, type Toasts } from "./toasts"
import { chatActKey, chatActNote } from "./workspace/model/chat-act"
import {
  createQuestionFlights,
  defaultGatewayTiming,
  gatewaySource,
  measureWorkspace,
  paintedRoom,
  rememberedFilter,
  rememberedPins,
  heldFilesGateway,
  pageReader,
  artifactChangeHub,
  type ArtifactFollowClient,
  artifactsGateway,
  createArtifactDrafts,
  createDraftKeeper,
  draftStoreHere,
  keptDraftStoreHere,
  decisionsGateway,
  gatewaysReadIn,
  type DecisionSource,
  type DecisionInsightsSource,
  type DecisionsCallSource,
  type ChangesSource,
  type SetupSource,
  type WorkSource,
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
  readonly worktreesOf: WorktreesOf | undefined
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
  readonly sampleHearing: Hearing | undefined
  readonly replyStyle: ReplyStyleGateway | undefined
  readonly definitionsOf: ((gatewayId: string) => DefinitionsGateway) | undefined
  readonly worktreeSettings: WorktreeSettingsGateway | undefined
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
  readonly services?: ServicesSource
  readonly databases?: DatabasesSource
  readonly tools?: ToolChoices
  readonly requests?: RequestsSource
  readonly githubFeed: ConnectedFeed | undefined
  readonly voiceKey: WatchedVoiceKey | undefined
  readonly vault: VaultSource | undefined
  readonly heldFiles: HeldFileReader
  readonly readPage: PageReader
  readonly pullChecks: ReadsPullChecks
  readonly textMessages: TextMessages
  readonly subagents: SubagentSource
  readonly decisions: DecisionSource | undefined
  readonly decisionInsights: DecisionInsightsSource | undefined
  readonly decisionsCall: DecisionsCallSource | undefined
  readonly changes: ChangesSource | undefined
  readonly work: WorkSource | undefined
  readonly setups: SetupSource | undefined
  readonly chatFacts: ChatFactsReads | undefined
  readonly issues: IssuesSource | undefined
  readonly issueTimers: IssuesTimers
  readonly sshHosts: SshHostsController | undefined
  readonly toasts: Toasts
  readonly browserRuntime: BrowserRuntime
  readonly reminders: RemindersStore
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
    openTabs?: WorkspaceDependencies["openTabs"]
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
    connectRemote?: RemoteClientConnector
    sshHostOps?: Pick<SshHostsPorts, "forwards" | "run" | "open">
    binaryWs?: (gatewayId: string) => Promise<BinaryWsEndpoint | undefined>
    mockAgents?: boolean
  } = {},
): DesktopDependencies {
  const now = options.now ?? monotonicWallClock()
  const elapsed = options.elapsed ?? monotonicElapsed()
  const page = globalThis.window
  const after = (ms: number, run: () => void) => {
    const timer = page.setTimeout(run, ms)
    return () => page.clearTimeout(timer)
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
    ? lazyAsyncGateway(
        () =>
          settingsGatewaysCode.request().then((gateways) =>
            gateways.channelGateway({
              connected: () => source.connected(),
              agents: () => source.agents(),
            }),
          ),
        { issueSources: CHANNEL_GATEWAY_ISSUE_SOURCES },
      )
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
          onRegistrationsChanged: (changed) =>
            onListChanged(source, "remoteGateways.listChanged", changed),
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
        onChanged: (changed) => onListChanged(source, "handovers.listChanged", changed),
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
  const browserRuntime = createBrowserRuntime({
    bookmarks: windowBookmarksStore({
      connected: source && (() => source.connected()),
      after,
      retryMs: defaultGatewayTiming.retryMs,
      newId,
      raise: (failure) => toasts.raise(failure),
    }),
  })
  const reminders = windowReminders({
    port: source
      ? gatewayReminders({
          gateways: () =>
            followedGateways(LOCAL_GATEWAY_ID, gatewayRegistry?.list() ?? []),
          onGateways: (listener) => gatewayRegistry?.subscribe(listener) ?? (() => {}),
          clientOf: async (gatewayId) => (await clientOf(gatewayId)) as RemindersClient,
          after,
          retryMs: defaultGatewayTiming.retryMs,
        })
      : sampleReminders(LOCAL_GATEWAY_ID),
    places: chats,
    newId,
    after,
    retryMs: defaultGatewayTiming.retryMs,
    raise: (failure) => toasts.raise(failure),
  })
  const windowClients = source ? clientsSeen(() => source.connected()) : undefined
  if (windowClients)
    browserRuntime.agentTabs.follow((listener) =>
      windowClients.follow((client) =>
        listener(client as unknown as BrowserAgentFollowClient),
      ),
    )
  const publisher = windowClients
    ? windowPublisher({
        connected: windowClients.connected,
        after,
        retryMs: defaultGatewayTiming.retryMs,
      })
    : undefined
  const browserPages =
    windowClients && publisher
      ? pageTeller({
          windowId: publisher.windowId,
          connected: async () =>
            (await windowClients.connected()) as unknown as BrowserPagesClient,
          after,
          retryMs: defaultGatewayTiming.retryMs,
          now,
          history: () => listHistory(""),
          onHistory: (changed) => void listenHistory(changed),
        })
      : undefined
  const linkedDevices = source
    ? (() => {
        const load = cachedLoad(() =>
          settingsGatewaysCode.request().then((gateways) =>
            gateways.linkedDevicesGateway({
              connected: () => source.connected(),
              after,
              newId,
            }),
          ),
        )
        return lazyAsyncGateway<LinkedDevicesGateway>(load, {
          pollMs: LINKED_DEVICES_POLL_MS,
          switchWaitMs: LINKED_DEVICES_SWITCH_WAIT_MS,
          follow: lazySubscription((handler) =>
            load().then((gateway) => gateway.follow(handler)),
          ),
        })
      })()
    : undefined
  const devices =
    source && linkedDevices
      ? devicesGateway({
          connected: () => source.connected(),
          machinesOn: callsAt,
          pairing: linkedDevices,
          followClient: (listener) => source.followClient(listener),
          gatewayPairing: lazyAsyncGateway<GatewayPairing>(
            () =>
              settingsGatewaysCode.request().then((gateways) =>
                gateways.gatewayPairing({
                  connected: () => source.connected(),
                  stage: options.stage ?? "prod",
                  connect: connectWindow,
                  newId,
                  after,
                }),
              ),
            { after },
          ),
          awsSetup: lazyAwsSetup(
            () =>
              settingsGatewaysCode.request().then((gateways) =>
                gateways.awsSetupGateway({
                  connected: () => source.connected(),
                  timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
                  openInBrowser: options.openInBrowser ?? openInBrowser(false),
                }),
              ),
            Intl.DateTimeFormat().resolvedOptions().timeZone,
            options.openInBrowser ?? openInBrowser(false),
          ),
        })
      : undefined
  if (devices && !options.reviewNotices)
    devices.onWaiting(
      waitingPhoneNotices(browserPhoneNotifier(() => openPlace("devices"))),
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
  const readPage = pageReader(heldFiles, chats)
  const pullChecks: ReadsPullChecks = {
    checks: createPullChecks({ elapsed, after }),
    placeOf: (sessionId) => {
      if (sessionId === undefined) throw new Error("a card here is in a chat")
      const { gatewayId } = chats.runsOn(sessionId)
      return {
        gateway: gatewayId,
        read: async (pull) => readPull(await callsAt(gatewayId), pull),
      }
    },
  }
  const textMessages = textMessagesThrough(async () => {
    if (!source) throw new Error("This window is not connected")
    return (await source.connected()) as WindowGatewayClient
  })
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
  const keptDrafts = source ? keptDraftStoreHere() : undefined
  const draftKeeper = keptDrafts
    ? createDraftKeeper({
        store: keptDrafts,
        gateways: {
          ...docGateways,
          standing: (name) =>
            isReachedGatewayId(name) ? "unknown" : docGateways.standing(name),
          onChange: (listener) => {
            docGateways.onStandings(listener)
            reached?.subscribe(listener)
          },
        },
        after,
      })
    : undefined
  const liveDocs = source
    ? loadedLiveDocs(async () => {
        const mod = await liveDocsCode.request()
        return mod.windowLiveDocs({
          client: async (gatewayId) => (await clientOf(gatewayId)) as WindowGatewayClient,
          binaryWs:
            options.binaryWs ??
            (async (gatewayId) => {
              if (!mod.isBinaryWsEnabled(page)) return undefined
              const known = gatewayRegistry
                ?.list()
                .find((each) => each.gatewayId === gatewayId)
              const isLocal = known?.isLocal ?? gatewayId === LOCAL_GATEWAY_ID
              const sessionUrl = ((await clientOf(gatewayId)) as WindowGatewayClient)
                .sessionUrl
              const rawUrl = (isLocal ? options.ownGatewayUrl : known?.url) ?? sessionUrl
              const bearerToken = await mod.resolveBinaryWsToken({
                isLocal,
                gatewayId,
                sessionUrl,
                wsUrl: mod.binaryWsUrlOf(rawUrl),
                bridged: options.bridged,
                registryToken: (id) => gatewayRegistry?.bearerToken?.(id),
              })
              return mod.mintBinaryWsEndpoint({ rawUrl, bearerToken, after })
            }),
          gateways: docGateways,
          after,
          now,
          retryMs: defaultGatewayTiming.retryMs,
          notSaved: (lost) =>
            new Promise<void>((seen) =>
              toasts.raise({ ...notSavedNote("", lost), seen }),
            ),
        })
      })
    : samples?.liveDocs
  const installedApps = source
    ? lazyAsyncGateway<InstalledAppsGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.installedAppsGateway(() => source.connected())),
      )
    : samples?.installedApps
  const activeInsightsWorkspaceId = () =>
    activeWorkspace?.snapshot().activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const gatewayInsights = lazyDecisionInsights(activeInsightsWorkspaceId, () =>
    settingsGatewaysCode.request().then((gateways) =>
      gateways.decisionInsightsGateway({
        connected: async (gatewayId) =>
          (await clientOf(gatewayId)) as WindowGatewayClient,
        activeWorkspaceId: activeInsightsWorkspaceId,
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
      }),
    ),
  )
  const deviceSignOuts = announcement()
  const settingsGateways = (
    connected: () => Promise<WindowGatewayClient>,
    gatewayId: () => string,
  ): WorkspaceSettingsGateways => {
    const open = options.openInBrowser ?? openInBrowser(false)
    const calls = connected
    const loadMcpServers = cachedLoad(() =>
      settingsGatewaysCode
        .request()
        .then((gateways) => gateways.mcpServersGateway({ connected, after })),
    )
    return {
      mcpServers: lazyAsyncGateway<McpServersGateway>(loadMcpServers, {
        limits: MCP_SERVERS_LIMITS,
        follow: lazySubscription((handler) =>
          loadMcpServers().then((gateway) => gateway.follow(handler)),
        ),
      }),
      agentRuntimes: lazyAsyncGateway<AgentRuntimesGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.agentRuntimesGateway({ connected: calls })),
      ),
      decisionSettings: lazyAsyncGateway<DecisionSettingsGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) =>
            gateways.decisionSettingsGateway(gatewayInsights.helperOn(gatewayId)),
          ),
      ),
      boat: lazyAsyncGateway<BoatGateway>(
        () =>
          settingsGatewaysCode
            .request()
            .then((gateways) => gateways.boatGateway(calls, open)),
        { open, pollMs: BOAT_POLL_MS },
      ),
      nessaCloud: lazyAsyncGateway<NessaCloudGateway>(
        () =>
          settingsGatewaysCode.request().then((gateways) =>
            gateways.nessaCloudGateway(calls, open, undefined, () => {
              const isHere = gatewayId() === LOCAL_GATEWAY_ID
              return (status) => {
                if (isHere) handedOver?.asks.signedInAs(status)
              }
            }),
          ),
        { open, pollMs: NESSA_CLOUD_POLL_MS },
      ),
      cloud: {
        usage: gatewayUsage({ connected: calls, changes: [windowReturns(window)] }),
        devices: gatewayCloudDevices({
          connected: calls,
          signOuts: deviceSignOuts,
          changes: [
            windowReturns(window),
            pageShown(document),
            everySoOften(after, cloudDevicesMs),
          ],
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
      },
      nessaCloudWebhooks: lazyAsyncGateway<NessaCloudWebhooksGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.nessaCloudWebhooksGateway(connected)),
      ),
      worktreeSettings: lazyAsyncGateway<WorktreeSettingsGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.worktreeSettingsGateway(calls)),
      ),
      replyStyle: lazyAsyncGateway<ReplyStyleGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.replyStyleGateway(calls)),
      ),
      teams: lazyAsyncGateway<TeamsGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.teamsGateway({ connected: calls, newId })),
      ),
      usage: lazyAsyncGateway<UsageGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.usageGateway({ connected: calls, newId })),
      ),
      enterprise: lazyAsyncGateway<EnterpriseGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.enterpriseGateway({ connected: calls })),
      ),
      enterpriseAdmin: lazyAsyncGateway<EnterpriseAdmin>(() =>
        settingsGatewaysCode.request().then((gateways) =>
          gateways.enterpriseAdminGateway({
            connected: calls,
            signIn: gateways.hostedAdminSignIn({
              gatewayUrl: () => {
                const id = gatewayId()
                const known = gatewayRegistry
                  ?.list()
                  .find((each) => each.gatewayId === id)
                return known?.isLocal ? options.ownGatewayUrl : known?.url
              },
              now,
              hostedReturn: windowHostedReturn,
              openInBrowser: open,
            }),
          }),
        ),
      ),
      agent37: lazyAsyncGateway<Agent37Gateway>(() =>
        settingsGatewaysCode.request().then((gateways) => gateways.agent37Gateway(calls)),
      ),
      rentedMachines: lazyAsyncGateway<RentedMachinesGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.rentedMachinesGateway(calls)),
      ),
      awayKeys: lazyAsyncGateway<AwayKeysGateway>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.awayKeysGateway(calls)),
      ),
      github: lazyAsyncGateway<GithubGateway>(
        () =>
          settingsGatewaysCode.request().then((gateways) =>
            gateways.githubGateway({
              connected: calls,
              accounts: {
                gatewayId,
                told: (from, accountId) => {
                  chatFacts?.account(from, accountId)
                  pullChecks.checks.signedInAs(from, accountId)
                },
              },
            }),
          ),
        { pollMs: GITHUB_POLL_MS },
      ),
    }
  }
  const settingsGatewaysById = new Map<string, EnvironmentGateways>()
  const settingsGatewaysOf = (id: string): EnvironmentGateways => {
    const held = settingsGatewaysById.get(id)
    if (held) return held
    const made = settingsGateways(
      async () => (await clientOf(id)) as WindowGatewayClient,
      () => id,
    )
    settingsGatewaysById.set(id, made)
    return made
  }
  const definitionsById = new Map<string, DefinitionsGateway>()
  const definitionsOf = (id: string): DefinitionsGateway => {
    const held = definitionsById.get(id)
    if (held) return held
    const made = lazyAsyncGateway<DefinitionsGateway>(() =>
      settingsGatewaysCode.request().then((gateways) =>
        gateways.definitionsGateway({
          connected: async () => (await clientOf(id)) as WindowGatewayClient,
          newId,
        }),
      ),
    )
    definitionsById.set(id, made)
    return made
  }
  const environments = gatewayRegistry && registryEnvironments(gatewayRegistry)
  const agentDescriptionsOf =
    gatewayRegistry && describedAgentsByGateway(gatewayRegistry, after)
  const toolsSource = source
    ? lazyAsyncGateway<ToolsSource>(async () =>
        (await import("./tools/adapters/tools-gateway")).gatewayTools(callsAt),
      )
    : samples?.tools
  const tools =
    toolsSource &&
    toolChoices(toolsSource, (gatewayId, run) => {
      window.addEventListener("focus", run)
      const stop =
        gatewayId === LOCAL_GATEWAY_ID
          ? source?.followClient(run)
          : gatewayRegistry?.followSource(gatewayId, (remote) => remote.followClient(run))
      return () => {
        stop?.()
        window.removeEventListener("focus", run)
      }
    })
  const settingsEnvironments: SettingsEnvironments | undefined = environments && {
    descriptionsOf: agentDescriptionsOf,
    environments,
    gatewaysOf: settingsGatewaysOf,
    chat: environmentChatSettings(environments, settingsGatewaysOf, tools),
  }
  const activeGateways = source
    ? settingsGateways(activeWorkspaceClient, activeGatewayId)
    : noSettingsGateways
  const gatewayChanges = source
    ? lazyAsyncGateway<ChangesSource>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.changesGateway(callsAt, chats)),
      )
    : undefined
  const gatewayWork = source
    ? lazyAsyncGateway<WorkSource>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.workGateway(callsAt, chats, newId)),
      )
    : undefined
  const gatewaySetups = source
    ? lazyAsyncGateway<SetupSource>(() =>
        settingsGatewaysCode
          .request()
          .then((gateways) => gateways.setupGateway(callsAt, chats, newId)),
      )
    : undefined
  const chatFacts = gatewayChanges
    ? new ChatFactsReads(
        chatFactsSource({ changes: gatewayChanges, connected: callsAt, chats }),
        now,
      )
    : samples?.chatFacts
  return {
    workspace,
    ...(artifacts ? { artifacts } : {}),
    ...activeGateways,
    definitionsOf: source ? definitionsOf : undefined,
    ownCloud: source ? settingsGatewaysOf(LOCAL_GATEWAY_ID).cloud : samples?.cloud,
    settingsEnvironments,
    worktreesOf: environments
      ? (id) => settingsGatewaysOf(id).worktreeSettings
      : samples && (() => samples.worktrees),
    agentDescriptionsOf,
    ...(source
      ? { artifactChanges: artifactChangesHere }
      : sampleArtifacts
        ? { artifactChanges: sampleArtifacts }
        : {}),
    ...(artifactDrafts ? { artifactDrafts } : {}),
    ...(draftKeeper ? { draftKeeper } : {}),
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
      ? lazyAsyncGateway<NativeHooksGateway>(() =>
          settingsGatewaysCode
            .request()
            .then((gateways) =>
              gateways.nativeHooksGateway({ connected: () => source.connected() }),
            ),
        )
      : undefined,
    cookieHelpers: options.cookieHelpers,
    launchSources:
      source && options.mockAgents !== false
        ? (() => {
            const load = cachedLoad(() =>
              settingsGatewaysCode
                .request()
                .then((gateways) =>
                  gateways.launchSourcesGateway({ connected: () => source.connected() }),
                ),
            )
            return lazyAsyncGateway<LaunchSourcesGateway>(load, {
              onReconnected: lazySubscription((listener) =>
                load().then((gateway) => gateway.onReconnected(listener)),
              ),
            })
          })()
        : undefined,
    terminalResume: source
      ? lazyAsyncGateway<TerminalResumeGateway>(() =>
          settingsGatewaysCode
            .request()
            .then((gateways) =>
              gateways.terminalResumeGateway({ connected: () => source.connected() }),
            ),
        )
      : undefined,
    permissionRules: source
      ? lazyPermissionRules(() =>
          settingsGatewaysCode.request().then((gateways) =>
            gateways.permissionRulesGateway({
              connected: () => source.connected(),
              newId,
            }),
          ),
        )
      : undefined,
    vault: options.vault ?? (source ? gatewayVault(() => source.connected()) : undefined),
    linkedFolders: source
      ? lazyAsyncGateway<LinkedFolders>(() =>
          settingsGatewaysCode
            .request()
            .then((gateways) =>
              gateways.linkedFoldersGateway({ connected: () => source.connected() }),
            ),
        )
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
    outsideKeys: source
      ? lazyAsyncGateway<OutsideKeysGateway>(() =>
          settingsGatewaysCode
            .request()
            .then((gateways) => gateways.outsideKeysGateway(() => source.connected())),
        )
      : undefined,
    githubFeed: source ? () => source.connected() : samples?.githubFeed,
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
          source: simulatorsWhenUsed(
            async () =>
              (
                await import("./simulators/adapters/gateway/simulators")
              ).gatewaySimulators(() => callsAt(LOCAL_GATEWAY_ID), newId),
            newId,
          ),
          draw: drawOnCanvas,
        }
      : samples && { source: samples.simulators, draw: drawOnCanvas },
    services: source
      ? lazyAsyncGateway<ServicesSource>(async () =>
          (await import("./services/adapters/gateway/services")).gatewayServices(
            callsAt,
            chats,
            newId,
          ),
        )
      : samples?.services,
    tools,
    databases: source
      ? lazyAsyncGateway<DatabasesSource>(async () =>
          (await import("./databases/adapters/databases-gateway")).gatewayDatabases(
            callsAt,
            chats,
          ),
        )
      : samples?.databases,
    requests: source
      ? lazyAsyncGateway<RequestsSource>(async () =>
          (await import("./requests/adapters/requests-gateway")).gatewayRequests(
            callsAt,
            chats,
            now,
          ),
        )
      : samples?.requests,
    secrets: source ? secretsGateway(() => source.connected()) : sampleSecretsGateway(),
    voiceKey: source
      ? watchedVoiceKey(voiceKeyGateway(() => source.connected()))
      : undefined,
    sharing: source
      ? lazyAsyncGateway<SharingSource>(() =>
          settingsGatewaysCode
            .request()
            .then((gateways) =>
              gateways.sharingGateway({ connected: () => source.connected() }),
            ),
        )
      : (samples?.sharing ?? options.sharing),
    channels: gatewayRegistry
      ? multiChannelGateway(gatewayRegistry)
      : (samples?.channels ?? options.channels),
    paths: options.paths,
    terminals: gatewayRegistry
      ? multiTerminalGateway(gatewayRegistry, chats)
      : (samples?.terminals ?? options.terminals),
    windowPublisher: publisher,
    browserPages,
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
    openTabs: options.openTabs ?? keptTabsStorage(),
    questionFlights: createQuestionFlights(),
    chatActs: {
      failed: (failure) => toasts.raise(chatActNote(failure)),
      asked: (act, sessionId) => toasts.resolve(chatActKey(act, sessionId)),
    },
    widgets,
    subagents,
    issueTimers: { now, after },
    sshHosts,
    toasts,
    browserRuntime,
    reminders,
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
    sampleHearing: samples?.hearing,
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
        ? lazyAsyncGateway<PublishedOutputs>(() =>
            settingsGatewaysCode.request().then((gateways) =>
              gateways.outputsGateway({
                connected: callsAt,
                newId,
              }),
            ),
          )
        : undefined),
    changes: gatewayChanges ?? samples?.changes,
    work: gatewayWork ?? samples?.work,
    setups: gatewaySetups ?? samples?.setups,
    chatFacts,
    heldFiles,
    readPage,
    pullChecks,
    textMessages,
  }
}

const liveDocsCode = lazyCode(
  "Live documents",
  () => import("./live-docs/adapters/window-live-docs"),
)

const settingsGatewaysCode = lazyCode(
  "Settings gateways",
  () => import("./settings/adapters/lazy-settings-gateways"),
)

function lazyAwsSetup(
  load: () => Promise<AwsSetupGateway>,
  timeZone: string,
  open: (url: string) => void,
): AwsSetupGateway {
  const ready = cachedLoad(load)
  return lazyAsyncGateway<AwsSetupGateway>(ready, {
    pollMs: AWS_SETUP_POLL_MS,
    signIn: lazyAsyncGateway<AwsSignInGateway>(
      () => ready().then((gateway) => gateway.signIn),
      {
        timeZone,
        pollMs: AWS_SIGN_IN_POLL_MS,
        openingPollMs: AWS_SIGN_IN_OPENING_POLL_MS,
        open,
      },
    ),
  })
}

type InsightsGateway = DecisionInsightsSource & {
  helperOn(gatewayId: () => string): Pick<DecisionInsightsSource, "helper" | "setHelper">
}

function lazyDecisionInsights(
  workspaceId: () => string,
  load: () => Promise<InsightsGateway>,
): InsightsGateway {
  let loaded: InsightsGateway | undefined
  let loading: Promise<InsightsGateway> | undefined
  const listeners = new Set<() => void>()
  let stopInner: (() => void) | undefined
  const ready = () =>
    (loading ??= load().then(
      (gateway) => {
        loaded = gateway
        if (listeners.size > 0 && !stopInner) {
          stopInner = gateway.subscribe(() => {
            for (const listener of [...listeners]) listener()
          })
          for (const listener of [...listeners]) listener()
        }
        return gateway
      },
      (cause: unknown) => {
        loading = undefined
        throw cause
      },
    ))
  return {
    workspaceId,
    read: (projectId) => ready().then((gateway) => gateway.read(projectId)),
    rules: (projectId) => ready().then((gateway) => gateway.rules(projectId)),
    queue: () => (loaded ? loaded.queue() : emptyHelperQueue),
    readQueueAgain: () => {
      void ready().then(
        (gateway) => gateway.readQueueAgain(),
        () => {},
      )
    },
    explain: (sessionId, askId, reason) =>
      ready().then((gateway) => gateway.explain(sessionId, askId, reason)),
    changeRule: (projectId, change) =>
      ready().then((gateway) => gateway.changeRule(projectId, change)),
    helper: (projectId) => ready().then((gateway) => gateway.helper(projectId)),
    setHelper: (projectId, change, baseRev) =>
      ready().then((gateway) => gateway.setHelper(projectId, change, baseRev)),
    forgetNote: (noteId) => ready().then((gateway) => gateway.forgetNote(noteId)),
    showAnyway: (sessionId, askId) =>
      ready().then((gateway) => gateway.showAnyway(sessionId, askId)),
    subscribe: (listener) => {
      listeners.add(listener)
      if (loaded) {
        if (!stopInner)
          stopInner = loaded.subscribe(() => {
            for (const each of [...listeners]) each()
          })
      } else {
        void ready().catch(() => {})
      }
      return () => {
        listeners.delete(listener)
        if (listeners.size === 0 && stopInner) {
          stopInner()
          stopInner = undefined
        }
      }
    },
    helperOn: (gatewayId) => ({
      helper: (projectId) =>
        ready().then((gateway) => gateway.helperOn(gatewayId).helper(projectId)),
      setHelper: (projectId, change, baseRev) =>
        ready().then((gateway) =>
          gateway.helperOn(gatewayId).setHelper(projectId, change, baseRev),
        ),
    }),
  }
}

function lazyPermissionRules(
  load: () => Promise<PermissionRulesGateway>,
): PermissionRulesGateway {
  let loading: Promise<PermissionRulesGateway> | undefined
  const ready = () =>
    (loading ??= load().catch((cause: unknown) => {
      loading = undefined
      throw cause
    }))
  return {
    read: () => ready().then((gateway) => gateway.read()),
    revoke: (ruleId, requestId) =>
      ready().then((gateway) => gateway.revoke(ruleId, requestId)),
    trustedApps: {
      read: () =>
        ready().then((gateway) => {
          if (!gateway.trustedApps) return { ok: false } as const
          return gateway.trustedApps.read()
        }),
      untrust: (server, requestId) =>
        ready().then((gateway) => {
          if (!gateway.trustedApps) return { ok: false } as const
          return gateway.trustedApps.untrust(server, requestId)
        }),
    },
  }
}

const noSettingsGateways: Record<keyof WorkspaceSettingsGateways, undefined> = {
  mcpServers: undefined,
  agentRuntimes: undefined,
  decisionSettings: undefined,
  boat: undefined,
  nessaCloud: undefined,
  cloud: undefined,
  nessaCloudWebhooks: undefined,
  replyStyle: undefined,
  worktreeSettings: undefined,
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
  ArtifactFollowClient & {
    readonly files: ClientFiles
    on(event: ListChanged, handler: () => void): () => void
    readonly live: LiveFeeds
  }

type ListChanged = "remoteGateways.listChanged" | "handovers.listChanged"

function onListChanged(
  source: Pick<GatewaySource<WindowGatewayClient>, "followClient">,
  event: ListChanged,
  changed: () => void,
): () => void {
  let offEvent = () => {}
  let offState = () => {}
  let seen = false
  const stop = source.followClient((client) => {
    offEvent()
    offState()
    offEvent = client.on(event, changed)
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
}

function reviewWaiting(host: HostNotices | undefined): NoticeSources {
  const notices = host
    ? hostReviewNotices(host)
    : waitingReviewNotices(
        browserReviewNotifier((conversationId) => {
          openReview(conversationId)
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
  const onTimersRang = waiting.rings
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
      onTimersRang,
      imageBytes,
    })
  const source: GatewaySource<WindowGatewayClient> = gatewaySource({
    connect,
    clock,
    onReviewWaiting,
    onAsksWaiting,
    onTimersRang,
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
