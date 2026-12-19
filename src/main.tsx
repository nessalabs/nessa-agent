import { VaultProvider, nativeVault } from "./vault"
import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "./styles.css"

import { AgentSetupProvider, SetupGate } from "./onboarding"
import { nativeAgentApiKeys } from "./onboarding/adapters/agent-api-key"
import { App } from "./panel"
import { ClockProvider, monotonicElapsed } from "./clock"
import { ClipboardProvider, HeldFilesProvider } from "./conversation"
import { SessionLifecycle } from "./session"
import { makeStore } from "./store"
import { createDependencies } from "./composition/dependencies"

import { BrowserApplication } from "./composition/browser"
import {
  hasNativeHost,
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

// The host opens setup in its own window; that window paints setup and nothing
// else, and the panel window paints the panel and nothing else. So the setup
// branch is given no children: the panel tree below belongs to the other window
// and mounting it here would create a panel in a window that is closing.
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
const panel = (
  <Provider store={store}>
    {/* Where its transcripts read held files back from: the conversation effects'. */}
    <AgentSetupProvider source={agentSetup}>
      <ClipboardProvider write={writeClipboardText}>
        <HeldFilesProvider read={dependencies.conversation.readHeldFile} save={saveFile}>
          <ClockProvider now={dependencies.now} elapsed={monotonicElapsed()}>
            <App
              onProviderSignIn={terminalSignIn.signIn}
              canSignInToProvider={terminalSignIn.available}
              attachmentResources={dependencies.attachments}
              canChoosePaths={dependencies.canChoosePaths}
              digest={dependencies.digest}
              followConversationChoices={dependencies.followConversationChoices}
              onOpenNessa={hasNativeHost() ? () => void openNessaApp() : undefined}
            />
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

// The load fallback in index.html stays on screen until hostStartup answers;
// with the window's size it centres in the panel instead of its corner box.
if (windowSurface() === "panel")
  void windowSize().then(publishWindowSize, () => undefined)

// Asked before anything is mounted (ADR 221): a host that could not put itself
// together answers nothing else, so the panel below would only fail in pieces.
// An unanswerable question is treated as ready, which is what this page did
// before it could ask.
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
    renderApplication()
  })

function renderApplication() {
  root.render(
    <React.StrictMode>
      <RootBoundary>
        <StartupMounted />
        {windowSurface() === "setup" ? (
          <Provider store={store}>
            <VaultProvider source={hasNativeHost() ? nativeVault : undefined}>
              <SetupGate agents={dependencies.agents} apiKeys={nativeAgentApiKeys} />
            </VaultProvider>
            <SessionLifecycle dependencies={dependencies} />
          </Provider>
        ) : !hasNativeHost() && environment.conversation.backend === "local" ? (
          <ClipboardProvider write={writeClipboardText}>
            <BrowserApplication environment={environment} />
          </ClipboardProvider>
        ) : (
          panel
        )}
      </RootBoundary>
    </React.StrictMode>,
  )
}
