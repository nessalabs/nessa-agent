import { useCallback, useEffect, useMemo, useState } from "react"
import { isAuthenticationFailure } from "../session/adapters/client/authentication-failure"
import { Provider } from "react-redux"
import { ClockProvider, monotonicElapsed } from "../clock"
import {
  AgentPagesProvider,
  type AgentPages,
  conversationTabSnapshot,
  createKeptPages,
  HeldFilesProvider,
  TextMessagesProvider,
  PullChecksProvider,
  restoreConversations,
} from "../conversation"
import { createTabStorage } from "../conversation/adapters/browser/tab-storage"
import { App } from "../panel"
import {
  BrowserSignIn,
  canUseGateway,
  SessionLifecycle,
  signOutBrowserSession,
} from "../session"
import {
  browserSessionUrl,
  connectBrowserSession,
  createBrowserAuth,
} from "../session/adapters/client/browser-auth"
import { makeStore } from "../store"
import type { Environment } from "../env/environment"
import { maintainBrowserSession } from "../session/adapters/lifecycle/browser-renewal"
import { saveFile } from "../host"
import { createDependencies } from "./dependencies"
import { BrowserSetupGate } from "./browser-gate"
import { pageReads } from "./page-reads"

function createScope(
  environment: Environment,
  auth: ReturnType<typeof createBrowserAuth>,
) {
  const dependencies = createDependencies({
    environment,
    connectSession: () =>
      connectBrowserSession({
        auth,
        stage: environment.stage,
        clientId: "nessa-browser",
        surfaceKind: "web",
        pageUrl: window.location.href,
      }),
  })
  const store = makeStore(dependencies)
  const tabStorage = createTabStorage({
    getItem: (key) => window.localStorage.getItem(key),
    setItem: (key, value) => window.localStorage.setItem(key, value),
  })
  let ownerKey = ""
  let savedText = ""
  const unsubscribe = store.subscribe(() => {
    const state = store.getState()
    if (!canUseGateway(state.session)) return
    const owner = state.session.hello
    const nextKey = JSON.stringify([
      owner.gatewayId,
      owner.organizationId,
      owner.principalId,
    ])
    if (ownerKey !== nextKey) {
      ownerKey = nextKey
      savedText = ""
      const saved = tabStorage.read(owner)
      if (saved) {
        store.dispatch(restoreConversations(saved))
        return
      }
    }
    const refs = conversationTabSnapshot(state.conversation)
    const text = JSON.stringify(refs)
    if (text !== savedText) {
      savedText = text
      tabStorage.write(owner, refs)
    }
  })
  return {
    dependencies,
    store,
    kept: createKeptPages(dependencies.keptPages),
    dispose: () => {
      unsubscribe()
      dependencies.session.get()?.close()
      dependencies.attachments.retain({ needed: new Set(), previews: new Set() })
    },
  }
}
type Scope = ReturnType<typeof createScope>

function BrowserSession({
  scope,
  pages,
  error,
  onDisconnect,
  onTerminalFailure,
}: {
  scope: Scope
  pages: AgentPages | undefined
  error?: string
  onDisconnect: () => void
  onTerminalFailure: (error: unknown) => void
}) {
  const scoped = useMemo(
    () =>
      pages && {
        ...pages,
        read: pageReads(scope.dependencies.conversation),
        kept: scope.kept,
      },
    [pages, scope],
  )
  return (
    <BrowserSetupGate dependencies={scope.dependencies}>
      <SessionLifecycle
        dependencies={scope.dependencies}
        onTerminalFailure={onTerminalFailure}
      />
      <HeldFilesProvider
        read={scope.dependencies.conversation.readHeldFile}
        save={saveFile}
      >
        <ClockProvider now={scope.dependencies.now} elapsed={monotonicElapsed()}>
          <AgentPagesProvider value={scoped}>
            <PullChecksProvider value={scope.dependencies.pullChecks}>
              <TextMessagesProvider value={scope.dependencies.textMessages}>
                <App
                  attachmentResources={scope.dependencies.attachments}
                  canChoosePaths={scope.dependencies.canChoosePaths}
                  digest={scope.dependencies.digest}
                  openPillStorage={() => window.localStorage}
                  followConversationChoices={scope.dependencies.followConversationChoices}
                  onSignOut={onDisconnect}
                  sessionError={error}
                />
              </TextMessagesProvider>
            </PullChecksProvider>
          </AgentPagesProvider>
        </ClockProvider>
      </HeldFilesProvider>
    </BrowserSetupGate>
  )
}

export function BrowserApplication({
  environment,
  pages,
}: {
  environment: Environment
  pages: AgentPages | undefined
}) {
  const [auth] = useState(() =>
    createBrowserAuth(window.fetch.bind(window), {
      getItem: (key) => window.sessionStorage.getItem(key),
      setItem: (key, value) => window.sessionStorage.setItem(key, value),
      removeItem: (key) => window.sessionStorage.removeItem(key),
    }),
  )
  const [scope, setScope] = useState<Scope | null>(null)
  const [busy, setBusy] = useState(true)
  const [error, setError] = useState<string>()
  const [retry, setRetry] = useState(0)
  useEffect(() => {
    let disposed = false
    setBusy(true)
    setError(undefined)
    try {
      browserSessionUrl(window.location.href)
    } catch (cause) {
      setError((cause as Error).message)
      setBusy(false)
      return
    }
    void auth
      .restore()
      .then((signedIn) => {
        if (!disposed && signedIn) setScope(createScope(environment, auth))
      })
      .catch((cause: unknown) => {
        if (!disposed)
          setError(cause instanceof Error ? cause.message : "Unable to restore sign-in.")
      })
      .finally(() => {
        if (!disposed) setBusy(false)
      })
    return () => {
      disposed = true
    }
  }, [auth, environment, retry])
  const discardScope = useCallback(() => {
    scope?.dispose()
    setScope(null)
  }, [scope])
  const sessionEnded = useCallback(() => {
    discardScope()
    setError("Your session ended. Please sign in again.")
  }, [discardScope])
  const onTerminalFailure = useCallback(
    (cause: unknown) => {
      if (isAuthenticationFailure(cause)) sessionEnded()
    },
    [sessionEnded],
  )
  useEffect(() => {
    if (!scope) return
    return maintainBrowserSession({
      check: auth.restore,
      ended: sessionEnded,
      visible: () => document.visibilityState === "visible",
      subscribe: (check) => {
        document.addEventListener("visibilitychange", check)
        window.addEventListener("focus", check)
        return () => {
          document.removeEventListener("visibilitychange", check)
          window.removeEventListener("focus", check)
        }
      },
      schedule: (check) => {
        const timer = window.setInterval(check, 5 * 60 * 1000)
        return () => window.clearInterval(timer)
      },
    })
  }, [scope, auth, sessionEnded])
  async function disconnect() {
    setBusy(true)
    setError(undefined)
    try {
      await signOutBrowserSession(discardScope, auth.logout)
    } catch (cause) {
      setError(
        cause instanceof Error
          ? cause.message
          : "Server sign-out could not be confirmed.",
      )
    } finally {
      setBusy(false)
    }
  }
  async function connect(token: string) {
    setBusy(true)
    setError(undefined)
    try {
      browserSessionUrl(window.location.href)
      await auth.login(token)
      setScope(createScope(environment, auth))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Unable to sign in.")
    } finally {
      setBusy(false)
    }
  }
  if (!scope)
    return (
      <BrowserSignIn
        busy={busy}
        error={error}
        onConnect={connect}
        onRetry={error ? () => setRetry((value) => value + 1) : undefined}
      />
    )
  return (
    <Provider store={scope.store}>
      <BrowserSession
        scope={scope}
        pages={pages}
        error={error}
        onDisconnect={disconnect}
        onTerminalFailure={onTerminalFailure}
      />
    </Provider>
  )
}
