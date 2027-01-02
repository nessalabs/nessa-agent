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
import { guideWriter, GithubFeedProvider } from "./github-issues"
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
  chooseChannelResources,
  homeFolder,
  openGatewayConfig,
  installMenuShortcuts,
  onPathsDragged,
  host,
  loadAssignedGatewayEndpoint,
  onCallPillPress,
  setCallPill,
  hearsSpeech,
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
import {
  AgentPagesProvider,
  ClipboardProvider,
  createLivePage,
  HeldFilesProvider,
  TextMessagesProvider,
  PullChecksProvider,
  monotonicWallClock,
} from "../conversation"
import { agentPageFrame } from "./widgets/app/ui/agent-page-frame"
import { recordedWindow } from "../diagnostics/recorded-window"
import { ClockProvider } from "../clock"
import { RemindersProvider } from "./reminders"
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
import { BrowserRuntimeProvider } from "./browser/browser-runtime"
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
  DefinitionsProvider,
} from "./settings"
import { makeDesktopStore } from "./store"
import { DesktopIconFamilyProvider } from "./ui/icons"
import { DesktopWindow } from "./ui/desktop-window"
import { platformFor, sandboxFor, WidgetRegistryProvider } from "./widgets"
import { SubagentsProvider } from "./subagents"
import { createCaptureArbiter } from "../capture"
import {
  dictationOnPill,
  draftsAndBoxes,
  DictationProvider,
  lazyDictation,
  SpokenBoxes,
  storeDrafts,
} from "./dictation"
import { hostSpeech } from "../dictation/adapters/host-speech"
import {
  callOnPill,
  followWithPill,
  keepCallChat,
  lazyTransports,
  storeConversations,
  windowActs,
  useVoiceStartDecisions,
  VoiceController,
  voiceDecisionsCallAdapter,
  VoiceProvider,
} from "./voice"
import { SecretsProvider } from "./secrets"
import { ToolsContext } from "./tools/ui/tools-context"
import { DatabasesProvider } from "./databases/ui/databases-context"
import { RequestsProvider } from "./requests/ui/requests-context"
import {
  bindConversationTitles,
  bindNoticeAccess,
  openReview,
  showWaitingReviews,
} from "./workspace/adapters/gateway/review-notices"
import { followFeature, followSimpleMode } from "./app-mode"
import { startInOwnWorktree } from "./workspace/adapters/store/base-commands"
import { followStartsInOwnWorktree } from "./workspace/adapters/storage/usual-place-preference"
import { ChatFactsProvider } from "./chat-card"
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
  sessionOf,
  workspaceActions,
  WorkProvider,
  type ActiveWorkspacePort,
  type ActiveWorkspaceRegistry,
  type DecisionInsightsSource,
  type DecisionsCallSource,
  type GatewaySnapshot,
  type PathPicker,
} from "./workspace"
import { WindowVaultDialog } from "./ui/vault-dialog"
import { CloudProvider } from "./cloud"
import { NewSignInNotice } from "./cloud-devices"
import { LibraryProvider } from "./library"
import { ServicesContext } from "./services/ui/services-context"
import { SimulatorsContext } from "./simulators/ui/simulators-context"
import { MachineFoldersContext } from "./folder-picker/ui/machine-folders-context"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "./styles.css"

document.documentElement.dataset.nessaModule = "started"

const recorded = recordedWindow(recordWindowFailure)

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
  const windowZoom: WindowZoomHost | null = hasNativeHost()
    ? { apply: setDesktopZoom }
    : null
  const nativeNotices = host.kind === "macos" || host.kind === "linux"
  if (nativeNotices) {
    bindNoticeAccess({
      read: reviewNoticeAccess,
      ask: askReviewNoticeAccess,
      blocked:
        "Blocked in System Settings › Notifications. Allow Nessa there to turn them on.",
    })
    void onReviewNoticeOpened((conversationId) => {
      openReview(conversationId)
    })
    window.addEventListener("focus", showWaitingReviews)
  }
  const runtimeHost: AgentRuntimesHost =
    backend === "host"
      ? { kind: "local", name: host.kind === "macos" ? "this Mac" : "this computer" }
      : { kind: "remote", name: "the server" }
  const pickers = backend === "host" && host.filePicker
  const agentProgramPicker = pickers ? chooseAgentProgram : undefined
  const channelPaths: PathPicker | undefined = pickers
    ? {
        home: homeFolder,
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
          resources: async () => [],
        }
      : undefined
  function bridgedConnect(host: boolean) {
    const credentialSource = host ? nativeCredentialSource() : undefined
    return credentialSource && { credentialSource, stage: environment.stage }
  }
  const pageSandbox = sandboxFor(host.kind, document, sandboxSchemeRegistered())
  const dependencies = createDesktopDependencies({
    vault: hasNativeHost() ? nativeVault : undefined,
    cookieHelpers: hasNativeHost() ? nativeCookieHelpers : undefined,
    terminalSignIn: { open: signInToProvider, available: providerLoginAvailable },
    paths: channelPaths,
    openInBrowser: openInBrowser(hasNativeHost()),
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
      sandbox: pageSandbox,
      platform: platformFor(host.kind),
    },
  })
  const agentPages = pageSandbox && {
    live: createLivePage(),
    Frame: agentPageFrame(pageSandbox),
    read: dependencies.readPage,
  }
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
  const guides = guideWriter(store)
  void dependencies.sshHosts?.sync()
  followFeature("auto-approval-start", (auto) =>
    store.dispatch(workspaceActions.startingAccessSet({ mode: auto ? "auto" : "ask" })),
  )
  followSimpleMode((isSimple) =>
    store.dispatch(workspaceActions.startsByItselfSet({ byItself: isSimple })),
  )
  followStartsInOwnWorktree((own) => store.dispatch(startInOwnWorktree(own)))
  bindConversationTitles((conversationId) => {
    const title = sessionOf(store.getState().workspace, conversationId)?.title.trim()
    return title ? title : null
  })
  const timers = {
    setTimeout: (run: () => void, ms: number) => window.setTimeout(run, ms),
    clearTimeout: (handle: unknown) => window.clearTimeout(handle as number),
  }
  const capture = createCaptureArbiter(() =>
    dependencies.toasts.raise({
      key: "microphone",
      title: "The microphone may still be on",
      body: "Quit Nessa to be sure it is off.",
    }),
  )
  const boxes = new SpokenBoxes()
  const speechAvailable = hearsSpeech()
  const tellDictation = (notice: { readonly title: string; readonly body?: string }) =>
    dependencies.toasts.raise({ key: "dictation", ...notice })
  const dictation =
    speechAvailable || dependencies.sampleHearing
      ? lazyDictation({
          speech: speechAvailable ? hostSpeech : dependencies.sampleHearing?.speech,
          load: () =>
            import("../dictation/adapters/load-dictation").then((module) =>
              module.createDictation({
                capture,
                hearsSpeech: speechAvailable,
                sampleHearing: dependencies.sampleHearing,
                drafts: draftsAndBoxes(storeDrafts(store), boxes),
                timers: { ...timers, now: dependencies.now },
                newToken: dependencies.newId,
                tell: tellDictation,
              }),
            ),
          tell: tellDictation,
        })
      : undefined
  const voice = dependencies.voice
    ? new VoiceController({
        gateway: dependencies.voice,
        transports: lazyTransports(capture),
        conversations: storeConversations(store),
        window: windowActs(store),
        timers,
      })
    : undefined
  if (voice) {
    keepCallChat({
      call: voice,
      hold: (sessionId) => void store.dispatch(holdSession({ sessionId })),
      has: (sessionId) => {
        const { workspace } = store.getState()
        return (
          sessionOf(workspace, sessionId) !== undefined ||
          Object.hasOwn(workspace.drafts, sessionId)
        )
      },
      onChats: (listener) => store.subscribe(listener),
    })
  }
  const onPill = {
    title: (sessionId: string) =>
      boxes.find(sessionId)?.name ??
      sessionOf(store.getState().workspace, sessionId)?.title ??
      null,
    onTitles: (listener: () => void) => store.subscribe(listener),
    showChat: (sessionId: string) => {
      const box = boxes.find(sessionId)
      if (box) box.show()
      else void store.dispatch(openSession({ sessionId }))
    },
  }
  const windowDictation = dictation && {
    controller: dictation,
    boxes,
    titleOf: onPill.title,
  }
  followWithPill(
    {
      set: setCallPill,
      onPress: (handler) => {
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
    [
      ...(dictation ? [dictationOnPill({ dictation, ...onPill })] : []),
      ...(voice ? [callOnPill({ call: voice, ...onPill })] : []),
    ],
  )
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

  void preloadReplyMarkdown()
  startHighlightWorkers()

  const readWorkspace = () => store.getState().workspace.status === "ready"
  function useWorkspaceRead(): boolean {
    return React.useSyncExternalStore(store.subscribe, readWorkspace)
  }

  function DesktopRoot() {
    const workspaceRead = useWorkspaceRead()
    return (
      <React.StrictMode>
        <StartupMounted />
        <BrowserRuntimeProvider runtime={dependencies.browserRuntime}>
          <VaultProvider
            source={dependencies.vault}
            dialog={WindowVaultDialog}
            autoUnlock={hasNativeHost() && workspaceRead}
          >
            <AgentSetupProvider source={agentSetup}>
              <Provider store={store}>
                <WidgetRegistryProvider registry={dependencies.widgets}>
                  <ClockProvider now={dependencies.now} elapsed={dependencies.elapsed}>
                    <SubagentsProvider source={dependencies.subagents}>
                      <DesktopIconFamilyProvider>
                        <McpServersProvider
                          gateway={dependencies.mcpServers}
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
                                              <AgentPagesProvider value={agentPages}>
                                                <TextMessagesProvider
                                                  value={dependencies.textMessages}
                                                >
                                                  <PullChecksProvider
                                                    value={dependencies.pullChecks}
                                                  >
                                                    <TerminalSourceProvider
                                                      source={dependencies.terminals}
                                                    >
                                                      <DecisionsProvider
                                                        source={dependencies.decisions}
                                                      >
                                                        <WorkProvider
                                                          source={dependencies.work}
                                                          setups={dependencies.setups}
                                                        >
                                                          <ChangesProvider
                                                            source={dependencies.changes}
                                                          >
                                                            <ChatFactsProvider
                                                              reads={
                                                                dependencies.chatFacts
                                                              }
                                                            >
                                                              <NativeHooksProvider
                                                                gateway={
                                                                  dependencies.nativeHooks
                                                                }
                                                                cookieHelpers={
                                                                  dependencies.cookieHelpers
                                                                }
                                                              >
                                                                <LaunchSourcesProvider
                                                                  gateway={
                                                                    dependencies.launchSources
                                                                  }
                                                                  available={
                                                                    environment.mockAgents
                                                                  }
                                                                >
                                                                  <AgentRuntimesProvider
                                                                    descriptionsOf={
                                                                      dependencies.agentDescriptionsOf
                                                                    }
                                                                    gateway={
                                                                      dependencies.agentRuntimes
                                                                    }
                                                                    host={runtimeHost}
                                                                    pickFile={
                                                                      agentProgramPicker
                                                                    }
                                                                    newId={
                                                                      dependencies.newId
                                                                    }
                                                                  >
                                                                    <EnvironmentsProvider
                                                                      source={
                                                                        dependencies.settingsEnvironments
                                                                      }
                                                                      worktreesOf={
                                                                        dependencies.worktreesOf
                                                                      }
                                                                      decisions={
                                                                        dependencies.decisionSettings
                                                                      }
                                                                      host={runtimeHost}
                                                                      pickFile={
                                                                        agentProgramPicker
                                                                      }
                                                                      newId={
                                                                        dependencies.newId
                                                                      }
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
                                                                            value={
                                                                              permissionGrants
                                                                            }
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
                                                                                    <DefinitionsProvider
                                                                                      gatewayOf={
                                                                                        dependencies.definitionsOf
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
                                                                                                  guides={
                                                                                                    guides
                                                                                                  }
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
                                                                                                    <DictationProvider
                                                                                                      dictation={
                                                                                                        windowDictation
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
                                                                                                                  <NewSignInNotice
                                                                                                                    sources={
                                                                                                                      dependencies.ownCloud
                                                                                                                    }
                                                                                                                  />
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
                                                                                                                      <ServicesContext.Provider
                                                                                                                        value={
                                                                                                                          dependencies.services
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
                                                                                                                            <ToolsContext
                                                                                                                              value={
                                                                                                                                dependencies.tools
                                                                                                                              }
                                                                                                                            >
                                                                                                                              <DatabasesProvider
                                                                                                                                value={
                                                                                                                                  dependencies.databases
                                                                                                                                }
                                                                                                                              >
                                                                                                                                <RequestsProvider
                                                                                                                                  value={
                                                                                                                                    dependencies.requests
                                                                                                                                  }
                                                                                                                                >
                                                                                                                                  <SecretsProvider
                                                                                                                                    value={
                                                                                                                                      dependencies.secrets
                                                                                                                                    }
                                                                                                                                  >
                                                                                                                                    <RemindersProvider
                                                                                                                                      store={
                                                                                                                                        dependencies.reminders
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
                                                                                                                                    </RemindersProvider>
                                                                                                                                  </SecretsProvider>
                                                                                                                                </RequestsProvider>
                                                                                                                              </DatabasesProvider>
                                                                                                                            </ToolsContext>
                                                                                                                          </LibraryProvider>
                                                                                                                        </MachineFoldersContext.Provider>
                                                                                                                      </ServicesContext.Provider>
                                                                                                                    </SimulatorsContext.Provider>
                                                                                                                  </RentedMachinesProvider>
                                                                                                                </CloudProvider>
                                                                                                              </WindowZoomProvider>
                                                                                                            </ColorSchemeCodeBlocks>
                                                                                                          </TooltipProvider>
                                                                                                        </DesktopDecisionPorts>
                                                                                                      </VoiceProvider>
                                                                                                    </DictationProvider>
                                                                                                  </VoiceKeyProvider>
                                                                                                </GithubFeedProvider>
                                                                                              </GithubProvider>
                                                                                            </Agent37Provider>
                                                                                          </InstalledAppsProvider>
                                                                                        </SharesProvider>
                                                                                      </TeamsProvider>
                                                                                    </DefinitionsProvider>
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
                                                            </ChatFactsProvider>
                                                          </ChangesProvider>
                                                        </WorkProvider>
                                                      </DecisionsProvider>
                                                    </TerminalSourceProvider>
                                                  </PullChecksProvider>
                                                </TextMessagesProvider>
                                              </AgentPagesProvider>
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
        </BrowserRuntimeProvider>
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
  if (new URLSearchParams(search).get("workspace-preview") !== "switcher")
    return undefined
  const localGateway: GatewaySnapshot = {
    gatewayId: LOCAL_GATEWAY_ID,
    label: "This Mac",
    url: "local",
    isLocal: true,
    status: "connected",
    updatedAtMs: 0,
  }
  let gateways: readonly GatewaySnapshot[] = [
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
  const listeners = new Set<(list: readonly GatewaySnapshot[]) => void>()
  const registry: ActiveWorkspaceRegistry = {
    list: () => gateways,
    organizations: () => gateways.filter((gateway) => !gateway.isLocal),
    subscribe(listener) {
      listeners.add(listener)
      listener(gateways)
      return () => listeners.delete(listener)
    },
    reconnect: () => {},
    async remove(gatewayId) {
      gateways = gateways.filter((gateway) => gateway.gatewayId !== gatewayId)
      for (const listener of listeners) listener(gateways)
    },
  }
  return createActiveWorkspaceController({
    registry,
    store: memoryActiveWorkspaceStore(),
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
