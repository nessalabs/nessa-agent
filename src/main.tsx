import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "./styles.css"

import { AgentSetupProvider } from "./onboarding/ui/selected-agent-setup"
import { nativeAgentApiKeys } from "./onboarding/adapters/agent-api-key"
import { App } from "./panel"
import { ClockProvider, monotonicElapsed } from "./clock"
import {
  AgentPagesProvider,
  ClipboardProvider,
  createKeptPages,
  createLivePage,
  createMessageEdits,
  HeldFilesProvider,
  MessageEditsProvider,
  TextMessagesProvider,
  PullChecksProvider,
  type AgentPages,
  type LivePage,
} from "./conversation"
import { SessionLifecycle } from "./session"
import { makeStore } from "./store"
import { createDependencies } from "./composition/dependencies"
import { startAsks } from "./composition/asks"
import { panelDictation } from "./composition/panel-dictation"
import { DictationProvider } from "./dictation/ui/dictation-context"
import { useMotionInEffect } from "./desktop/adapters/motion-preference"
import { sandboxFor } from "./desktop/widgets/app/adapters/dom/sandbox-origin"
import { agentPageFrame } from "./desktop/widgets/app/ui/agent-page-frame"
import { startPanelPages } from "./composition/panel-pages"
import { reportPanelUse } from "./composition/panel-use"
import { BrowserApplication } from "./composition/browser"
import { pageReads } from "./composition/page-reads"
import {
  hasNativeHost,
  hearsSpeech,
  installMenuShortcuts,
  signInToProvider,
  providerLoginAvailable,
  hostStartup,
  copyNessaToApplications,
  observeNessaInstall,
  quitNessa,
  openNessaApp,
  tellPanelUse,
  restartNessa,
  saveFile,
  writeClipboardText,
  windowSize,
  windowSurface,
  host,
  sandboxSchemeRegistered,
} from "./host"
import { StartupMounted, StartupRefused } from "./startup"
import { RootBoundary } from "./startup/ui/root-boundary"
import { reportWithComponents } from "./startup/ui/render-error"
import type { AskedPlace } from "./panel/adapters/asked-place"
import { hostPanelAccess } from "./panel/adapters/panel-access"
import { publishWindowSize } from "./panel/adapters/panel-frame"
import { offersScreen } from "./panel/adapters/panel-screen"

import { environmentFromVite } from "./env/vite"
import { gatewaySignIn } from "./provider-authentication/adapters/gateway-sign-in"
import { installDevConsoleForwarding } from "./diagnostics/dev-console"

document.documentElement.dataset.nessaModule = "started"

if (import.meta.env.DEV) installDevConsoleForwarding()
void installMenuShortcuts()

const environment = environmentFromVite()
const dependencies = createDependencies({ environment })
let askedPlace: AskedPlace | null = null
const store = makeStore({
  ...dependencies,
  conversation: offersScreen(dependencies.conversation, () => askedPlace),
})

const container = document.getElementById("root")
if (!container) throw new Error("missing #root")

const terminalSignIn = gatewaySignIn(() => dependencies.session.get() ?? undefined, {
  open: signInToProvider,
  available: providerLoginAvailable,
})
const agentSetup = hasNativeHost()
  ? {
      readiness: dependencies.agents,
      apiKeys: nativeAgentApiKeys,
      signIn: terminalSignIn.signIn,
      loginAvailable: terminalSignIn.available,
    }
  : undefined
const sandbox = sandboxFor(host.kind, document, sandboxSchemeRegistered())
const isPanelWindow = hasNativeHost() && windowSurface() === "panel"
const elapsed = monotonicElapsed()
const speech = hearsSpeech() && isPanelWindow ? panelDictation(elapsed) : undefined
const edits = createMessageEdits()

function WindowMotion() {
  useMotionInEffect()
  return null
}

const panel = (
  <Provider store={store}>
    <WindowMotion />
    <MessageEditsProvider value={edits}>
      <AgentSetupProvider source={agentSetup}>
        <ClipboardProvider write={writeClipboardText}>
          <HeldFilesProvider
            read={dependencies.conversation.readHeldFile}
            save={saveFile}
          >
            <ClockProvider now={dependencies.now} elapsed={elapsed}>
              <DictationProvider dictation={speech?.dictation}>
                <App
                  access={isPanelWindow ? hostPanelAccess : undefined}
                  onProviderSignIn={terminalSignIn.signIn}
                  canSignInToProvider={terminalSignIn.available}
                  attachmentResources={dependencies.attachments}
                  canChoosePaths={dependencies.canChoosePaths}
                  digest={dependencies.digest}
                  openPillStorage={() => window.localStorage}
                  followConversationChoices={dependencies.followConversationChoices}
                  onOpenNessa={hasNativeHost() ? () => void openNessaApp() : undefined}
                  speechNotices={speech?.notices}
                />
              </DictationProvider>
            </ClockProvider>
          </HeldFilesProvider>
        </ClipboardProvider>
      </AgentSetupProvider>
      {dependencies.usesLocalSession && <SessionLifecycle dependencies={dependencies} />}
    </MessageEditsProvider>
  </Provider>
)

const root = createRoot(container, {
  onUncaughtError: reportWithComponents,
  onCaughtError: reportWithComponents,
})

const pagesWith = (live: LivePage): AgentPages | undefined =>
  sandbox && {
    live,
    Frame: agentPageFrame(sandbox),
    read: pageReads(dependencies.conversation),
    kept: createKeptPages(dependencies.keptPages),
  }

async function pagesOf(): Promise<AgentPages | undefined> {
  if (!isPanelWindow) return pagesWith(createLivePage())
  try {
    return pagesWith(await startPanelPages(store, edits))
  } catch (error) {
    console.warn("Panel pages: this panel is not watched, so it shows none", error)
    return undefined
  } finally {
    const tellUseAgain = reportPanelUse(store, edits, tellPanelUse)
    askedPlace = startAsks(store, dependencies, tellUseAgain)
  }
}

if (windowSurface() === "panel")
  void windowSize().then(publishWindowSize, () => undefined)

void Promise.all([
  hostStartup().catch(() => ({ state: "ready" }) as const),
  pagesOf(),
]).then(([startup, pages]) => {
  if (startup.state !== "ready") {
    root.render(
      <React.StrictMode>
        <StartupMounted />
        <StartupRefused
          startup={startup}
          onMoveToApplications={copyNessaToApplications}
          observeInstall={observeNessaInstall}
          onTryAgain={() => void restartNessa()}
          onQuit={() => void quitNessa()}
        />
      </React.StrictMode>,
    )
    return
  }
  if (windowSurface() === "setup")
    return import("./composition/setup-window").then(
      ({ SetupWindow }) =>
        renderApplication(<SetupWindow dependencies={dependencies} store={store} />),
      (cause: unknown) => renderApplication(<NotLoaded cause={cause} />),
    )
  return renderApplication(
    <AgentPagesProvider value={pages}>
      <PullChecksProvider value={dependencies.pullChecks}>
        <TextMessagesProvider value={dependencies.textMessages}>
          {!hasNativeHost() && environment.conversation.backend === "local" ? (
            <ClipboardProvider write={writeClipboardText}>
              <BrowserApplication environment={environment} pages={pages} />
            </ClipboardProvider>
          ) : (
            panel
          )}
        </TextMessagesProvider>
      </PullChecksProvider>
    </AgentPagesProvider>,
  )
})

function NotLoaded({ cause }: { cause: unknown }): never {
  throw cause
}

function renderApplication(window: React.ReactNode) {
  root.render(
    <React.StrictMode>
      <RootBoundary>
        <StartupMounted />
        {window}
      </RootBoundary>
    </React.StrictMode>,
  )
}
