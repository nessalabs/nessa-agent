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
import { ClipboardProvider, HeldFilesProvider } from "./conversation"
import { SessionLifecycle } from "./session"
import { makeStore } from "./store"
import { createDependencies } from "./composition/dependencies"
import { startAsks } from "./composition/asks"
import { panelDictation } from "./composition/panel-dictation"
import { DictationProvider } from "./dictation/ui/dictation-context"
import { BrowserApplication } from "./composition/browser"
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
  restartNessa,
  saveFile,
  writeClipboardText,
  windowSize,
  windowSurface,
} from "./host"
import { StartupMounted, StartupRefused } from "./startup"
import { RootBoundary } from "./startup/ui/root-boundary"
import { reportWithComponents } from "./startup/ui/render-error"
import { publishWindowSize } from "./panel/adapters/panel-frame"

import { environmentFromVite } from "./env/vite"
import { gatewaySignIn } from "./provider-authentication/adapters/gateway-sign-in"
import { installDevConsoleForwarding } from "./diagnostics/dev-console"

document.documentElement.dataset.nessaModule = "started"

if (import.meta.env.DEV) installDevConsoleForwarding()
void installMenuShortcuts()

const environment = environmentFromVite()
const dependencies = createDependencies({ environment })
const store = makeStore(dependencies)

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
const elapsed = monotonicElapsed()
const speech =
  hearsSpeech() && windowSurface() === "panel" ? panelDictation(elapsed) : undefined
const panel = (
  <Provider store={store}>
    <AgentSetupProvider source={agentSetup}>
      <ClipboardProvider write={writeClipboardText}>
        <HeldFilesProvider read={dependencies.conversation.readHeldFile} save={saveFile}>
          <ClockProvider now={dependencies.now} elapsed={elapsed}>
            <DictationProvider dictation={speech?.dictation}>
              <App
                onProviderSignIn={terminalSignIn.signIn}
                canSignInToProvider={terminalSignIn.available}
                attachmentResources={dependencies.attachments}
                canChoosePaths={dependencies.canChoosePaths}
                digest={dependencies.digest}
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
  </Provider>
)

const root = createRoot(container, {
  onUncaughtError: reportWithComponents,
  onCaughtError: reportWithComponents,
})

if (hasNativeHost() && windowSurface() === "panel") startAsks(store, dependencies)

if (windowSurface() === "panel")
  void windowSize().then(publishWindowSize, () => undefined)

void hostStartup()
  .catch(() => ({ state: "ready" }) as const)
  .then((startup) => {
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
      !hasNativeHost() && environment.conversation.backend === "local" ? (
        <ClipboardProvider write={writeClipboardText}>
          <BrowserApplication environment={environment} />
        </ClipboardProvider>
      ) : (
        panel
      ),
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
