import {
  Agent37Provider,
  BoatProvider,
  RentedMachinesProvider,
  ReplyStyleProvider,
} from "./settings/ui/settings-wiring"
import { hostGrants } from "./permissions/adapters/host-grants"
import { offeredPermissions } from "./permissions/model/permissions"
import type { PermissionGrants } from "./permissions/model/grant-port"
import { PermissionGrantsProvider } from "./permissions/ui/permission-grants-context"
import { TerminalSourceProvider } from "./workspace/ui/terminals/terminal-source"
import { openInBrowser } from "./settings/adapters/boat-gateway"
import { nativeCookieHelpers } from "./settings/adapters/cookie-helpers-source"
import { InstalledAppsProvider } from "./installed-apps/ui/installed-apps-context"
import { TeamsProvider } from "./settings/ui/teams-context"
import { SharesProvider } from "./shares"
import { DevicesProvider } from "./devices"
import { GithubFeedProvider } from "./github-issues"
import { ToastsProvider } from "./toasts"
import { OrgLinkProvider } from "./org-link"
import { IssuesProvider } from "./issues"
import { projectMockOn } from "./model/project-mock"
import { VaultProvider, nativeVault } from "../vault"
import { hasNativeHost } from "../host"
import { nativeAgentApiKeys } from "../onboarding/adapters/agent-api-key"
import { AgentSetupProvider } from "../onboarding/ui/selected-agent-setup"
import {
  assignedAgentReadiness,
  refreshedAgentReadiness,
} from "../onboarding/adapters/agents"
import type { WindowClient } from "@nessa/client/internal"
import type { SignInAgent } from "../provider-authentication/model/recovery"
import * as React from "react"
import { Provider } from "react-redux"
import { TooltipProvider } from "@nessa-ui/react/tooltip"
import { tooltipRestMs, tooltipWarmMs } from "./adapters/use-window-tooltips"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { startHighlightWorkers } from "@nessa-ui/react/lib/start-highlight-workers"
import {
  askReviewNoticeAccess,
  chooseAgentProgram,
  chooseAppFolder,
  chooseChannelFolder,
  chooseChannelResources,
  homeFolder,
  openGatewayConfig,
  installMenuShortcuts,
  onPathsDragged,
  host,
  loadAssignedGatewayEndpoint,
  onCallPillPress,
  setCallPill,
  onReviewNoticeOpened,
  reviewNoticeAccess,
  syncReviewNotices,
  sandboxSchemeRegistered,
  setDesktopColorScheme,
  setDesktopZoom,
  moveWindow,
  toggleWindowZoom,
  signInToProvider,
  providerLoginAvailable,
  saveFile,
  writeClipboardText,
  holdSshForwards,
  retrySshForward,
  onSshForwardChanged,
  runSshHost,
  openSshHost,
  recordWindowFailure,
} from "../host"
import { ClipboardProvider, HeldFilesProvider, monotonicWallClock } from "../conversation"
import { recordedWindow } from "../diagnostics/recorded-window"
import { ClockProvider } from "../clock"
import { environmentFromVite } from "../env/vite"
import {
  connectBrowserSession,
  createBrowserAuth,
  isAuthenticationFailure,
  loadHostedBrowserSignIn,
  nativeCredentialSource,
  returnedFromProvider,
  takeLoginCode,
} from "../session"
import { StartupMounted } from "../startup/ui/mounted-signal"
import { createDesktopDependencies } from "./dependencies"
import type { SampleWorkspace } from "./sample-workspace"
import type { SeededWindow } from "./seeded-window"
import { faviconSiteIcon } from "./workspace/adapters/favicon-site-icon"
import { SiteIconProvider } from "./workspace/ui/transcript/site-icon"
import { hostAppGateway, hostGateway } from "./adapters/host-gateway"
import { RootBoundary } from "../startup/ui/root-boundary"
import { followTitlebar } from "./adapters/titlebar"
import { followColorScheme } from "./adapters/color-scheme-preference"
import { ColorSchemeCodeBlocks } from "./ui/color-scheme-code-blocks"
import { WindowZoomProvider, type WindowZoomHost } from "./adapters/window-zoom"
import { workspaceBackend, type WorkspaceBackend } from "./model/workspace-backend"
import {
  GatewayRegistryProvider,
  GithubProvider,
  githubAvatar,
  LinkedDevicesProvider,
  McpServersProvider,
  LaunchSourcesProvider,
  AgentRuntimesProvider,
  type AgentRuntimesHost,
  NativeHooksProvider,
  NessaCloudProvider,
  NessaCloudWebhooksProvider,
  EnvironmentsProvider,
  TerminalResumeProvider,
  PermissionRulesProvider,
  VoiceKeyProvider,
} from "./settings"
import { makeDesktopStore } from "./store"
import { DesktopIconFamilyProvider } from "./ui/icons"
import { DesktopWindow } from "./ui/desktop-window"
import { platformFor, sandboxFor, WidgetRegistryProvider } from "./widgets"
import { SubagentsProvider } from "./subagents"
import { createCaptureArbiter } from "./capture"
import {
  followCallWithPill,
  keepCallChat,
  lazyTransports,
  storeConversations,
  useVoiceStartDecisions,
  VoiceController,
  voiceDecisionsCallAdapter,
  VoiceProvider,
} from "./voice"
import { SecretsProvider } from "./secrets"
import {
  bindConversationTitles,
  bindNoticeAccess,
  openReviewEvent,
  showWaitingReviews,
} from "./workspace/adapters/gateway/review-notices"
import { followFeature } from "./app-mode"
import {
  ActiveWorkspaceProvider,
  createActiveWorkspaceController,
  DecisionsProvider,
  DecisionPortsProvider,
  ChangesProvider,
  followWorkspace,
  holdSession,
  LOCAL_GATEWAY_ID,
  loadWorkspace,
  memoryActiveWorkspaceStore,
  openSession,
  workspaceActions,
  type ActiveWorkspacePort,
  type ActiveWorkspaceRegistry,
  type DecisionInsightsSource,
  type DecisionsCallSource,
  type GatewaySnapshot,
  type PathPicker,
} from "./workspace"
import { AccountKeyApprovals } from "./account-key"
import { WindowVaultDialog } from "./ui/vault-dialog"
import { CloudProvider } from "./cloud"
import { LibraryProvider } from "./library"
import { SimulatorsContext } from "./simulators/ui/simulators-context"
import { MachineFoldersContext } from "./folder-picker/ui/machine-folders-context"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "./styles.css"

document.documentElement.dataset.nessaModule = "started"

const recorded = recordedWindow(recordWindowFailure)

// Composition: the window's outside things and its widget plugins, then the
// store over them, then the tree. The store follows the workspace source for
// the window's life. Where the workspace comes from is `workspaceBackend`'s
// to say: the desktop app's own gateway, over the credential its host hands
// the panel (`adapters/host-gateway.ts`); a browser preview opened
// with `?gateway`, over the session this origin signed in to; a browser
// page whose query names a seeded run, on that in-memory workspace
// (`seeded-window.ts`); otherwise the sample (`model/workspace-backend.ts`).
const environment = environmentFromVite()
const permissionGrants: PermissionGrants | undefined =
  host.kind === "macos"
    ? {
        grants: hostGrants,
        offered: offeredPermissions({
          macos: true,
          guideTrial: environment.permissionGuideTrial,
        }),
      }
    : undefined
const backend = workspaceBackend(
  host.kind,
  window.location.search,
  environment.sampleWorkspace,
)
if (backend === "seeded")
  void import("./seeded-window").then(({ seededWindow }) =>
    startWindow(seededWindow(window.location.search), undefined),
  )
else if (backend === "sample")
  void import("./sample-workspace").then(({ sampleWorkspaceFor }) =>
    startWindow(undefined, sampleWorkspaceFor(window.location.search)),
  )
else startWindow(undefined, undefined)

function startWindow(
  seeded: SeededWindow | undefined,
  sample: SampleWorkspace | undefined,
) {
  const gateway = seeded ? undefined : windowGateway(backend)

  function windowGateway(
    backend: WorkspaceBackend,
  ): (() => Promise<WindowClient>) | undefined {
    switch (backend) {
      case "host":
        return hostGateway(environment)
      case "browser": {
        // This origin's sign-in, as the panel's browser surface keeps it.
        // Storage is reached at each use, so storage the browser blocks is
        // `createBrowserAuth`'s to survive rather than a throw before the
        // window renders.
        const auth = createBrowserAuth(window.fetch.bind(window), {
          getItem: (key) => window.sessionStorage.getItem(key),
          setItem: (key, value) => window.sessionStorage.setItem(key, value),
          removeItem: (key) => window.sessionStorage.removeItem(key),
        })
        let loginCode = takeLoginCode(window.location, (url) =>
          window.history.replaceState(window.history.state, "", url),
        )
        let hosted: ReturnType<typeof startHosted> | undefined
        const startHosted = () =>
          loadHostedBrowserSignIn().then(({ createHostedBrowserSignIn }) =>
            createHostedBrowserSignIn({
              fetch: window.fetch.bind(window),
              now: monotonicWallClock(),
              storage: {
                getItem: (key) => window.sessionStorage.getItem(key),
                setItem: (key, value) => window.sessionStorage.setItem(key, value),
                removeItem: (key) => window.sessionStorage.removeItem(key),
              },
              pageUrl: () => window.location.href,
              replace: (url) =>
                window.history.replaceState(window.history.state, "", url),
              navigate: (url) => window.location.assign(url),
              login: (token) => auth.login(token),
            }),
          )
        const hostedSignIn = () =>
          (hosted ??= startHosted().catch((error: unknown) => {
            hosted = undefined
            throw error
          }))
        let returning: Promise<boolean> | undefined = returnedFromProvider(
          window.location.href,
        )
          ? hostedSignIn().then((signIn) => signIn.finish())
          : undefined
        return async () => {
          const code = loginCode
          loginCode = undefined
          if (code) await auth.claim(code).catch(() => undefined)
          const back = returning
          returning = undefined
          if (back) await back
          const connect = () =>
            connectBrowserSession({
              auth,
              stage: environment.stage,
              clientId: "nessa-browser",
              surfaceKind: "desktop",
              pageUrl: window.location.href,
            })
          try {
            return (await connect()).client
          } catch (error) {
            if (isAuthenticationFailure(error) && (await (await hostedSignIn()).start()))
              return new Promise<never>(() => {})
            throw error
          }
        }
      }
      case "sample":
      case "seeded":
        return undefined
    }
  }
  followColorScheme(setDesktopColorScheme)
  void installMenuShortcuts()
  if (hasNativeHost())
    followTitlebar(document, { move: moveWindow, zoom: toggleWindowZoom })
  // The app zooms its own page with ⌘=, ⌘- and ⌘0. A
  // browser's zoom is the browser's, so there the window binds none of it.
  const windowZoom: WindowZoomHost | null = hasNativeHost()
    ? { apply: setDesktopZoom }
    : null
  // In the app on macOS and Linux, a waiting review is the system's notice,
  // which the host shows and takes back: the webview has no notifications of
  // its own there. Opening one brings this window forward on its conversation.
  // Coming back to the window sends the waiting set again, so a notice the
  // system refused before notifications were allowed (in System Settings, say)
  // is shown.
  const nativeNotices = host.kind === "macos" || host.kind === "linux"
  if (nativeNotices) {
    bindNoticeAccess({
      read: reviewNoticeAccess,
      ask: askReviewNoticeAccess,
      blocked:
        "Blocked in System Settings › Notifications. Allow Nessa there to turn them on.",
    })
    void onReviewNoticeOpened((conversationId) => {
      window.dispatchEvent(openReviewEvent(conversationId))
    })
    window.addEventListener("focus", showWaitingReviews)
  }
  const runtimeHost: AgentRuntimesHost =
    backend === "host"
      ? { kind: "local", name: host.kind === "macos" ? "this Mac" : "this computer" }
      : { kind: "remote", name: "the server" }
  const pickers = backend === "host" && host.filePicker
  const agentProgramPicker = pickers ? chooseAgentProgram : undefined
  // The system's pickers for a new channel's paths, in the app on macOS and
  // Windows. Linux has no picker of its own yet, and a browser none at all, so
  // there a channel's folder is made for it and it takes no resources.
  const channelPaths: PathPicker | undefined = pickers
    ? {
        home: homeFolder,
        folder: chooseChannelFolder,
        resources: chooseChannelResources,
        drops: (watch) => {
          let stop: (() => void) | null = null
          let stopped = false
          void onPathsDragged(watch).then(
            (unlisten) => (stopped ? unlisten() : (stop = unlisten)),
            (error: unknown) => console.warn("Dropped files will not be heard", error),
          )
          return () => {
            stopped = true
            stop?.()
          }
        },
      }
    : projectMockOn
      ? {
          home: async () => "/Users/you",
          folder: async () => "/Users/you/code/studio-site",
          resources: async () => [],
        }
      : undefined
  function bridgedConnect(host: boolean) {
    const credentialSource = host ? nativeCredentialSource() : undefined
    return credentialSource && { credentialSource, stage: environment.stage }
  }
  const dependencies = createDesktopDependencies({
    vault: hasNativeHost() ? nativeVault : undefined,
    cookieHelpers: hasNativeHost() ? nativeCookieHelpers : undefined,
    terminalSignIn: { open: signInToProvider, available: providerLoginAvailable },
    paths: channelPaths,
    openInBrowser: openInBrowser(hasNativeHost()),
    // The window's navigation policy hands an http(s) address to the person's
    // browser and keeps the window where it is (src-tauri/src/links.rs).
    gateway,
    ownGatewayUrl: backend === "browser" ? window.location.origin : undefined,
    bridged: bridgedConnect(gateway !== undefined && backend === "host"),
    connectApp:
      gateway !== undefined && backend === "host"
        ? hostAppGateway(environment)
        : undefined,
    stage: environment.stage,
    reviewNotices: nativeNotices ? { sync: syncReviewNotices } : undefined,
    workspace: seeded?.workspace,
    sample,
    initialWorkspaceChosen: backend === "host" ? undefined : true,
    now: seeded?.now,
    issues: seeded?.issues,
    terminals: seeded?.terminals,
    sshHostOps:
      backend === "host" && hasNativeHost()
        ? {
            forwards: {
              hold: holdSshForwards,
              retry: retrySshForward,
              onChanged: onSshForwardChanged,
            },
            run: runSshHost,
            open: openSshHost,
          }
        : undefined,
    mockAgents: environment.mockAgents,
    apps: {
      sandbox: sandboxFor(host.kind, document, sandboxSchemeRegistered()),
      platform: platformFor(host.kind),
    },
  })
  const activeWorkspace =
    dependencies.activeWorkspace ??
    (backend === "sample" ? previewActiveWorkspace(window.location.search) : undefined)
  const agentSetup =
    backend === "host" && gateway !== undefined
      ? {
          readiness: refreshedAgentReadiness(
            assignedAgentReadiness({
              endpoint: () => loadAssignedGatewayEndpoint(environment.stage),
            }),
            dependencies.readinessClient,
          ),
          apiKeys: nativeAgentApiKeys,
          signIn: (agent: SignInAgent) =>
            dependencies.signInToProvider?.(agent) ??
            Promise.reject(new Error("Provider sign-in is unavailable on this host.")),
          loginAvailable: (agent: SignInAgent) =>
            dependencies.providerLoginAvailable?.(agent) ?? Promise.resolve(false),
        }
      : undefined
  const store = makeDesktopStore(dependencies)
  void dependencies.sshHosts?.sync()
  // A simplified composer shows no access shield, so a chat started from it
  // begins at Auto approval rather than asking before every tool.
  followFeature("simplified-composer", (simplified) =>
    store.dispatch(
      workspaceActions.startingAccessSet({ mode: simplified ? "auto" : "ask" }),
    ),
  )
  bindConversationTitles((conversationId) => {
    const sessions = store.getState().workspace.sessions
    if (!Object.hasOwn(sessions, conversationId)) return null
    const title = sessions[conversationId].title.trim()
    return title.length > 0 ? title : null
  })
  // The window's voice call: the gateway mints it and names how to connect,
  // from every transport it may name; the conversation is the store's.
  const voice = dependencies.voice
    ? new VoiceController({
        gateway: dependencies.voice,
        transports: lazyTransports(createCaptureArbiter()),
        conversations: storeConversations(store),
        timers: {
          setTimeout: (run, ms) => window.setTimeout(run, ms),
          clearTimeout: (handle) => window.clearTimeout(handle as number),
        },
      })
    : undefined
  // While a call is open and its composer is not in view (this window is not
  // the one in front, or shows other chats), its switches float on a pill, the
  // host's second window. A browser has none, and there nothing is shown.
  if (voice) {
    // A call goes on while no pane shows its chat: the window keeps following
    // that chat, and a call whose chat is gone is ended.
    keepCallChat({
      call: voice,
      hold: (sessionId) => void store.dispatch(holdSession({ sessionId })),
      has: (sessionId) => {
        const { sessions, drafts } = store.getState().workspace
        return Object.hasOwn(sessions, sessionId) || Object.hasOwn(drafts, sessionId)
      },
      onChats: (listener) => store.subscribe(listener),
    })
    followCallWithPill({
      call: voice,
      pill: {
        set: setCallPill,
        onPress: (handler) => {
          // Listening is asked for, and answers later: a follow stopped before
          // then stops the listener as soon as it is there.
          let stop: (() => void) | null = null
          let stopped = false
          void onCallPillPress(handler).then(
            (unlisten) => (stopped ? unlisten() : (stop = unlisten)),
            (error: unknown) => console.warn("The call pill will not be heard", error),
          )
          return () => {
            stopped = true
            stop?.()
          }
        },
      },
      title: (sessionId) => {
        const sessions = store.getState().workspace.sessions
        return Object.hasOwn(sessions, sessionId) ? sessions[sessionId].title : null
      },
      onTitles: (listener) => store.subscribe(listener),
      // Focuses the pane that shows the chat, or opens it when none does. Not
      // the notice's path, which opens a chat only while a review waits in it.
      showChat: (sessionId) => void store.dispatch(openSession({ sessionId })),
    })
  }
  store.dispatch(followWorkspace())
  void store.dispatch(loadWorkspace()).then(() => {
    if (backend === "sample" && projectMockOn)
      void import("./sample-workspace").then(({ seedParkingMock }) =>
        seedParkingMock(
          store.dispatch as Parameters<typeof seedParkingMock>[0],
          () => store.getState().issues.places,
        ),
      )
  })

  const container = document.getElementById("root")
  if (!container) throw new Error("missing #root")

  // Agent replies are drawn by Words, which compiles its WebAssembly as it
  // loads; loading it now means the first reply never shows as plain text.
  void preloadReplyMarkdown()
  // Code and diffs take their colours in workers, so a long chat scrolled
  // quickly never waits on a highlighter.
  startHighlightWorkers()

  /** Whether the workspace has read its index once: its gateway answers. Vault
   * auto-unlock waits for it, so the dialog never asks a gateway that is not
   * there yet and shows "Secure storage is unavailable" for it. */
  const readWorkspace = () => store.getState().workspace.status === "ready"
  function useWorkspaceRead(): boolean {
    return React.useSyncExternalStore(store.subscribe, readWorkspace)
  }

  function DesktopRoot() {
    const workspaceRead = useWorkspaceRead()
    return (
      <React.StrictMode>
        <StartupMounted />
        <VaultProvider
          source={dependencies.vault}
          dialog={WindowVaultDialog}
          autoUnlock={hasNativeHost() && workspaceRead}
        >
          <AgentSetupProvider source={agentSetup}>
            <Provider store={store}>
              <WidgetRegistryProvider registry={dependencies.widgets}>
                {/* A seeded page freezes `now`. A duration, such as the light's
                  repaint, reads `elapsed` so that freeze cannot hold it open. */}
                <ClockProvider now={dependencies.now} elapsed={dependencies.elapsed}>
                  <SubagentsProvider source={dependencies.subagents}>
                    {/* Every icon in the window resolves through the family chosen in Settings. */}
                    <DesktopIconFamilyProvider>
                      <McpServersProvider
                        gateway={dependencies.mcpServers}
                        // The app's own gateway is on this computer: its config
                        // file can be opened here, where the host has an opener
                        // (macOS, Linux). A browser's may be anywhere.
                        openConfig={
                          backend === "host" &&
                          (host.kind === "macos" || host.kind === "linux")
                            ? openGatewayConfig
                            : undefined
                        }
                      >
                        <GatewayRegistryProvider
                          registry={dependencies.gatewayRegistry}
                          sshHosts={dependencies.sshHosts}
                        >
                          <ActiveWorkspaceProvider controller={activeWorkspace}>
                            <LinkedDevicesProvider gateway={dependencies.linkedDevices}>
                              <DevicesProvider gateway={dependencies.devices}>
                                <OrgLinkProvider orgLink={dependencies.orgLink}>
                                  <IssuesProvider
                                    source={dependencies.issues}
                                    timers={dependencies.issueTimers}
                                    newId={dependencies.newId}
                                  >
                                    <ClipboardProvider write={writeClipboardText}>
                                      <ToastsProvider toasts={dependencies.toasts}>
                                        <SiteIconProvider render={faviconSiteIcon}>
                                          <HeldFilesProvider
                                            read={dependencies.heldFiles}
                                            save={saveFile}
                                          >
                                            <TerminalSourceProvider
                                              source={dependencies.terminals}
                                            >
                                              <DecisionsProvider
                                                source={dependencies.decisions}
                                              >
                                                <ChangesProvider
                                                  source={dependencies.changes}
                                                >
                                                  <NativeHooksProvider
                                                    gateway={dependencies.nativeHooks}
                                                    cookieHelpers={
                                                      dependencies.cookieHelpers
                                                    }
                                                  >
                                                    <LaunchSourcesProvider
                                                      gateway={dependencies.launchSources}
                                                      available={environment.mockAgents}
                                                    >
                                                      <AgentRuntimesProvider
                                                        descriptionsOf={
                                                          dependencies.agentDescriptionsOf
                                                        }
                                                        gateway={
                                                          dependencies.agentRuntimes
                                                        }
                                                        host={runtimeHost}
                                                        pickFile={agentProgramPicker}
                                                        newId={dependencies.newId}
                                                      >
                                                        <EnvironmentsProvider
                                                          source={
                                                            dependencies.settingsEnvironments
                                                          }
                                                          decisions={
                                                            dependencies.decisionSettings
                                                          }
                                                          host={runtimeHost}
                                                          pickFile={agentProgramPicker}
                                                          newId={dependencies.newId}
                                                        >
                                                          <TerminalResumeProvider
                                                            gateway={
                                                              dependencies.terminalResume
                                                            }
                                                          >
                                                            <PermissionRulesProvider
                                                              gateway={
                                                                dependencies.permissionRules
                                                              }
                                                            >
                                                              <PermissionGrantsProvider
                                                                value={permissionGrants}
                                                              >
                                                                <BoatProvider
                                                                  gateway={
                                                                    dependencies.boat
                                                                  }
                                                                >
                                                                  <NessaCloudProvider
                                                                    gateway={
                                                                      dependencies.nessaCloud
                                                                    }
                                                                  >
                                                                    <NessaCloudWebhooksProvider
                                                                      gateway={
                                                                        dependencies.nessaCloudWebhooks
                                                                      }
                                                                    >
                                                                      <ReplyStyleProvider
                                                                        gateway={
                                                                          dependencies.replyStyle
                                                                        }
                                                                      >
                                                                        <TeamsProvider
                                                                          gateway={
                                                                            dependencies.teams
                                                                          }
                                                                          usage={
                                                                            dependencies.usage
                                                                          }
                                                                          enterprise={
                                                                            dependencies.enterprise
                                                                          }
                                                                          enterpriseAdmin={
                                                                            dependencies.enterpriseAdmin
                                                                          }
                                                                        >
                                                                          <SharesProvider
                                                                            gateway={
                                                                              dependencies.shares
                                                                            }
                                                                            reached={
                                                                              dependencies.reached
                                                                            }
                                                                          >
                                                                            <InstalledAppsProvider
                                                                              chooseAppFolder={
                                                                                pickers
                                                                                  ? chooseAppFolder
                                                                                  : undefined
                                                                              }
                                                                              gateway={
                                                                                dependencies.installedApps
                                                                              }
                                                                              outsideKeys={
                                                                                dependencies.outsideKeys
                                                                              }
                                                                              sandbox={
                                                                                dependencies.pageSandbox
                                                                              }
                                                                              appSessions={
                                                                                dependencies.appSessions
                                                                              }
                                                                            >
                                                                              <Agent37Provider
                                                                                gateway={
                                                                                  dependencies.agent37
                                                                                }
                                                                              >
                                                                                <GithubProvider
                                                                                  gateway={
                                                                                    dependencies.github
                                                                                  }
                                                                                  avatar={
                                                                                    githubAvatar
                                                                                  }
                                                                                >
                                                                                  <GithubFeedProvider
                                                                                    gateway={
                                                                                      dependencies.githubFeed
                                                                                    }
                                                                                    openUrl={openInBrowser(
                                                                                      hasNativeHost(),
                                                                                    )}
                                                                                  >
                                                                                    <VoiceKeyProvider
                                                                                      gateway={
                                                                                        dependencies.voiceKey
                                                                                      }
                                                                                    >
                                                                                      <VoiceProvider
                                                                                        controller={
                                                                                          voice
                                                                                        }
                                                                                        keys={
                                                                                          dependencies.voiceKey
                                                                                        }
                                                                                        title={(
                                                                                          sessionId,
                                                                                        ) => {
                                                                                          const sessions =
                                                                                            store.getState()
                                                                                              .workspace
                                                                                              .sessions
                                                                                          return Object.hasOwn(
                                                                                            sessions,
                                                                                            sessionId,
                                                                                          )
                                                                                            ? sessions[
                                                                                                sessionId
                                                                                              ]
                                                                                                .title
                                                                                            : null
                                                                                        }}
                                                                                        showChat={(
                                                                                          sessionId,
                                                                                        ) =>
                                                                                          void store.dispatch(
                                                                                            openSession(
                                                                                              {
                                                                                                sessionId,
                                                                                              },
                                                                                            ),
                                                                                          )
                                                                                        }
                                                                                      >
                                                                                        <DesktopDecisionPorts
                                                                                          insights={
                                                                                            dependencies.decisionInsights
                                                                                          }
                                                                                          fallbackCall={
                                                                                            dependencies.decisionsCall
                                                                                          }
                                                                                          voice={
                                                                                            voice
                                                                                          }
                                                                                          elapsed={
                                                                                            dependencies.elapsed
                                                                                          }
                                                                                        >
                                                                                          <TooltipProvider
                                                                                            delayDuration={
                                                                                              tooltipRestMs
                                                                                            }
                                                                                            skipDelayDuration={
                                                                                              tooltipWarmMs
                                                                                            }
                                                                                          >
                                                                                            <ColorSchemeCodeBlocks>
                                                                                              <WindowZoomProvider
                                                                                                value={
                                                                                                  windowZoom
                                                                                                }
                                                                                              >
                                                                                                <CloudProvider
                                                                                                  sources={
                                                                                                    dependencies.cloud
                                                                                                  }
                                                                                                  newId={
                                                                                                    dependencies.newId
                                                                                                  }
                                                                                                >
                                                                                                  <AccountKeyApprovals
                                                                                                    sources={
                                                                                                      dependencies.ownCloud
                                                                                                    }
                                                                                                  >
                                                                                                    <RentedMachinesProvider
                                                                                                      gateway={
                                                                                                        dependencies.rentedMachines
                                                                                                      }
                                                                                                      awayKeys={
                                                                                                        dependencies.awayKeys
                                                                                                      }
                                                                                                    >
                                                                                                      <SimulatorsContext.Provider
                                                                                                        value={
                                                                                                          dependencies.simulators
                                                                                                        }
                                                                                                      >
                                                                                                        <MachineFoldersContext.Provider
                                                                                                          value={
                                                                                                            dependencies.machineFolders
                                                                                                          }
                                                                                                        >
                                                                                                          <LibraryProvider
                                                                                                            folders={
                                                                                                              dependencies.libraryFolders
                                                                                                            }
                                                                                                          >
                                                                                                            <SecretsProvider
                                                                                                              value={
                                                                                                                dependencies.secrets
                                                                                                              }
                                                                                                            >
                                                                                                              <DesktopWindow
                                                                                                                hostKind={
                                                                                                                  host.kind
                                                                                                                }
                                                                                                                browserSurface={
                                                                                                                  host.kind ===
                                                                                                                  "browser"
                                                                                                                }
                                                                                                                inspectable={
                                                                                                                  import.meta
                                                                                                                    .env
                                                                                                                    .DEV
                                                                                                                }
                                                                                                              />
                                                                                                            </SecretsProvider>
                                                                                                          </LibraryProvider>
                                                                                                        </MachineFoldersContext.Provider>
                                                                                                      </SimulatorsContext.Provider>
                                                                                                    </RentedMachinesProvider>
                                                                                                  </AccountKeyApprovals>
                                                                                                </CloudProvider>
                                                                                              </WindowZoomProvider>
                                                                                            </ColorSchemeCodeBlocks>
                                                                                          </TooltipProvider>
                                                                                        </DesktopDecisionPorts>
                                                                                      </VoiceProvider>
                                                                                    </VoiceKeyProvider>
                                                                                  </GithubFeedProvider>
                                                                                </GithubProvider>
                                                                              </Agent37Provider>
                                                                            </InstalledAppsProvider>
                                                                          </SharesProvider>
                                                                        </TeamsProvider>
                                                                      </ReplyStyleProvider>
                                                                    </NessaCloudWebhooksProvider>
                                                                  </NessaCloudProvider>
                                                                </BoatProvider>
                                                              </PermissionGrantsProvider>
                                                            </PermissionRulesProvider>
                                                          </TerminalResumeProvider>
                                                        </EnvironmentsProvider>
                                                      </AgentRuntimesProvider>
                                                    </LaunchSourcesProvider>
                                                  </NativeHooksProvider>
                                                </ChangesProvider>
                                              </DecisionsProvider>
                                            </TerminalSourceProvider>
                                          </HeldFilesProvider>
                                        </SiteIconProvider>
                                      </ToastsProvider>
                                    </ClipboardProvider>
                                  </IssuesProvider>
                                </OrgLinkProvider>
                              </DevicesProvider>
                            </LinkedDevicesProvider>
                          </ActiveWorkspaceProvider>
                        </GatewayRegistryProvider>
                      </McpServersProvider>
                    </DesktopIconFamilyProvider>
                  </SubagentsProvider>
                </ClockProvider>
              </WidgetRegistryProvider>
            </Provider>
          </AgentSetupProvider>
        </VaultProvider>
      </React.StrictMode>
    )
  }

  recorded.rootIn(container).render(
    <RootBoundary>
      <DesktopRoot />
    </RootBoundary>,
  )
}

function previewActiveWorkspace(search: string): ActiveWorkspacePort | undefined {
  const mode = new URLSearchParams(search).get("workspace-preview")
  if (mode !== "switcher" && mode !== "first-launch") return undefined
  const localGateway: GatewaySnapshot = {
    gatewayId: LOCAL_GATEWAY_ID,
    label: "This Mac",
    url: "local",
    isLocal: true,
    status: "connected",
    updatedAtMs: 0,
  }
  let gateways: readonly GatewaySnapshot[] =
    mode === "switcher"
      ? [
          localGateway,
          {
            gatewayId: "org-acme",
            label: "Acme Corp",
            url: "wss://acme.example.com/",
            isLocal: false,
            status: "connected",
            updatedAtMs: 0,
          },
          {
            gatewayId: "org-beta",
            label: "Beta Labs",
            url: "wss://beta.example.com/",
            isLocal: false,
            status: "auth-refused",
            updatedAtMs: 0,
          },
        ]
      : [localGateway]
  const listeners = new Set<(list: readonly GatewaySnapshot[]) => void>()
  const registry: ActiveWorkspaceRegistry = {
    list: () => gateways,
    organizations: () => gateways.filter((gateway) => !gateway.isLocal),
    subscribe(listener) {
      listeners.add(listener)
      listener(gateways)
      return () => listeners.delete(listener)
    },
    async remove(gatewayId) {
      gateways = gateways.filter((gateway) => gateway.gatewayId !== gatewayId)
      for (const listener of listeners) listener(gateways)
    },
  }
  return createActiveWorkspaceController({
    registry,
    store: memoryActiveWorkspaceStore(
      mode === "switcher"
        ? { activeWorkspaceId: LOCAL_GATEWAY_ID, chosen: true }
        : undefined,
    ),
    initialChosen: mode === "switcher",
  })
}

function DesktopDecisionPorts({
  insights,
  fallbackCall,
  voice,
  elapsed,
  children,
}: {
  insights: DecisionInsightsSource | undefined
  fallbackCall: DecisionsCallSource | undefined
  voice: VoiceController | undefined
  elapsed: () => number
  children: React.ReactNode
}) {
  const startDecisions = useVoiceStartDecisions()
  const call = React.useMemo(() => {
    if (fallbackCall) return fallbackCall
    if (!voice) return undefined
    return voiceDecisionsCallAdapter({
      controller: voice,
      elapsed,
      ...(startDecisions ? { start: startDecisions } : {}),
    })
  }, [fallbackCall, voice, elapsed, startDecisions])
  return (
    <DecisionPortsProvider insights={insights} call={call}>
      {children}
    </DecisionPortsProvider>
  )
}
