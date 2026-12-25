import {
  createContext,
  useContext,
  useCallback,
  useRef,
  useState,
  useEffect,
  useMemo,
  useSyncExternalStore,
  type ComponentType,
  type ReactNode,
} from "react"
import { VaultController } from "../application/controller"
import type { BiometricStatus, VaultSource, VaultStatus } from "../application/ports"
import type { VaultDialogProps } from "./dialog"
import { usePortalContainer } from "@nessa-ui/react/lib/portal-container"
const VaultContext = createContext({
  source: undefined as VaultSource | undefined,
  ensure: async (_owner: symbol, _container: HTMLElement | null) => true,
  release: (_owner: symbol) => {},
  beginChange: (_owner: symbol): boolean => false,
  endChange: (_owner: symbol) => {},
  /** Counts closed vault dialogs, so protected readers read again after unlock. */
  settled: 0,
})
/** UI gate only: a missing provider adds no UI behavior; the gateway still owns
 * cryptographic admission. Native composition supplies its app-owned source. */
export function VaultProvider({
  source,
  dialog,
  autoUnlock = false,
  children,
}: {
  source: VaultSource | undefined
  dialog: ComponentType<VaultDialogProps>
  autoUnlock?: boolean
  children: ReactNode
}) {
  return source ? (
    <MountedVault source={source} dialog={dialog} autoUnlock={autoUnlock}>
      {children}
    </MountedVault>
  ) : (
    children
  )
}
interface Waiting {
  readonly request: Promise<boolean>
  readonly owners: Map<symbol, HTMLElement | null>
  byWindow: boolean
}
function MountedVault({
  source,
  dialog: Dialog,
  autoUnlock,
  children,
}: {
  source: VaultSource
  dialog: ComponentType<VaultDialogProps>
  autoUnlock: boolean
  children: ReactNode
}) {
  const controller = useMemo(() => new VaultController(source), [source])
  const view = useSyncExternalStore(controller.subscribe, controller.snapshot)
  const [container, setContainer] = useState<HTMLElement | null>(null)
  const waiting = useRef<Waiting | null>(null)
  const foregroundChange = useRef<symbol | null>(null)
  const [settled, setSettled] = useState(0)
  const closed = view.kind === "closed"
  useEffect(() => {
    if (closed) setSettled((count) => count + 1)
  }, [closed])
  const requestUnlock = useCallback(
    (showLoading = false) => {
      if (foregroundChange.current !== null) return Promise.resolve(false)
      return controller.ensure(showLoading)
    },
    [controller],
  )
  const waitingOn = useCallback((request: Promise<boolean>) => {
    if (waiting.current?.request === request) return waiting.current
    const now: Waiting = { request, owners: new Map(), byWindow: false }
    waiting.current = now
    setContainer(null)
    void request.then(() => {
      if (waiting.current !== now) return
      waiting.current = null
      setContainer(null)
    })
    return now
  }, [])
  const ensure = useCallback(
    (owner: symbol, target: HTMLElement | null) => {
      const request = requestUnlock()
      const { owners } = waitingOn(request)
      owners.set(owner, target)
      if (owners.keys().next().value === owner) setContainer(target)
      return request
    },
    [requestUnlock, waitingOn],
  )
  const beginChange = useCallback(
    (owner: symbol) => {
      if (foregroundChange.current !== null) return foregroundChange.current === owner
      const current = controller.snapshot()
      if ("busy" in current && current.busy) return false
      foregroundChange.current = owner
      controller.cancel()
      waiting.current = null
      setContainer(null)
      return true
    },
    [controller],
  )
  const endChange = useCallback((owner: symbol) => {
    if (foregroundChange.current !== owner) return
    foregroundChange.current = null
    setSettled((count) => count + 1)
  }, [])
  const release = useCallback(
    (owner: symbol) => {
      const now = waiting.current
      if (!now?.owners.delete(owner)) return
      setContainer(now.owners.values().next().value ?? null)
      if (now.owners.size > 0 || now.byWindow) return
      waiting.current = null
      controller.cancel()
    },
    [controller],
  )
  const context = useMemo(
    () => ({ ensure, release, source, beginChange, endChange, settled }),
    [ensure, release, source, beginChange, endChange, settled],
  )
  useEffect(() => {
    controller.activate()
    return () => controller.dispose()
  }, [controller])
  // On its own: a window that turns `autoUnlock` on later (once its gateway
  // answers) asks then, without disposing the controller it already has.
  useEffect(() => {
    if (autoUnlock) waitingOn(requestUnlock()).byWindow = true
  }, [autoUnlock, requestUnlock, waitingOn])
  useEffect(() => {
    window.addEventListener("focus", controller.refreshPending)
    return () => window.removeEventListener("focus", controller.refreshPending)
  }, [controller])
  return (
    <VaultContext.Provider value={context}>
      {children}
      {view.kind !== "closed" ? (
        <Dialog view={view} source={source} container={container} actions={controller} />
      ) : null}
    </VaultContext.Provider>
  )
}
export function useVaultUnlock() {
  const { ensure, release } = useContext(VaultContext)
  const container = usePortalContainer()
  const owner = useRef(Symbol("vault-requester")).current
  useEffect(() => () => release(owner), [release, owner])
  return useCallback(() => ensure(owner, container), [ensure, owner, container])
}
/** The explicit settings control shares this provider's owning connection. */
export function useVaultSource() {
  return useContext(VaultContext).source
}
/** Increments each time a vault dialog closes, so protected readers refresh after unlock. */
export function useVaultSettled() {
  return useContext(VaultContext).settled
}
/** Touch ID in Settings: whether it is offered here and on, read again each
 * time a vault dialog closes, and turning it off. Undefined until read, and
 * where the source has no Touch ID at all. */
export function useVaultTouchId() {
  const { source, settled } = useContext(VaultContext)
  const biometrics = source?.biometrics
  const [status, setStatus] = useState<BiometricStatus | undefined>()
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    if (!biometrics) return
    let live = true
    void biometrics.status().then((next) => {
      if (live) setStatus(next)
    })
    return () => {
      live = false
    }
  }, [biometrics, settled])
  const forget = useCallback(async () => {
    if (!biometrics) return
    setBusy(true)
    try {
      setStatus(await biometrics.forget())
    } finally {
      setBusy(false)
    }
  }, [biometrics])
  return status ? { ...status, busy, forget } : undefined
}
/** One explicit change dialog owns foreground presentation through recovery. */
export function useVaultChangeOwnership() {
  const { beginChange, endChange } = useContext(VaultContext)
  const owner = useRef(Symbol("vault-change-requester")).current
  useEffect(() => () => endChange(owner), [endChange, owner])
  return useMemo(
    () => ({
      begin: () => beginChange(owner),
      end: () => endChange(owner),
    }),
    [beginChange, endChange, owner],
  )
}

export function useVaultStanding() {
  const { source, settled } = useContext(VaultContext)
  const [standing, setStanding] = useState<VaultStatus | undefined>()
  useEffect(() => {
    if (!source) return
    let live = true
    source.status().then(
      (next) => {
        if (live) setStanding(next)
      },
      () => {},
    )
    return () => {
      live = false
    }
  }, [source, settled])
  return standing
}

export function useVaultForeground(
  onOpen: () => void,
  ready?: (ensure: () => Promise<boolean>) => Promise<boolean>,
) {
  const ensure = useVaultUnlock()
  const { begin, end } = useVaultChangeOwnership()
  const lifetime = useRef<symbol | null>(null)
  const opening = useRef<symbol | null>(null)
  useEffect(() => {
    lifetime.current = Symbol("mounted-vault-dialog")
    return () => {
      lifetime.current = null
      opening.current = null
      end()
    }
  }, [end])
  const open = async () => {
    if (opening.current || lifetime.current === null) return
    const mounted = lifetime.current
    const request = Symbol("opening-vault-dialog")
    opening.current = request
    try {
      const mayOpen = await (ready ? ready(ensure) : ensure())
      if (mayOpen && lifetime.current === mounted && begin()) onOpen()
    } finally {
      if (opening.current === request) opening.current = null
    }
  }
  return { open, end, ensure }
}
