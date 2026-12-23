import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { PublishSource } from "../../publish/application/ports"
import type { AccountKeySource, CopiesSource, UsageSource } from "../application/ports"
import { heldSource, type HeldPorts, type HeldSource } from "../application/held-source"
import type { HeldView } from "../model/held"

export interface CloudSources {
  readonly publish?: PublishSource
  readonly copies?: CopiesSource
  readonly accountKey?: AccountKeySource
  readonly usage?: UsageSource
  readonly vaultHere?: () => boolean
  readonly on?: (gatewayId: string) => CloudSources | undefined
}

interface CloudPorts {
  readonly sources: CloudSources
  readonly newId: () => string
}

const CloudContext = createContext<CloudPorts>({
  sources: {},
  newId: () => {
    throw new Error("No CloudProvider")
  },
})

export function CloudProvider({
  sources,
  newId,
  children,
}: {
  sources: CloudSources | undefined
  newId: () => string
  children: ReactNode
}) {
  const value = useMemo(() => ({ sources: sources ?? {}, newId }), [sources, newId])
  return <CloudContext.Provider value={value}>{children}</CloudContext.Provider>
}

export function CloudSourcesOf({
  sources,
  children,
}: {
  sources: CloudSources | undefined
  children: ReactNode
}) {
  const outer = useContext(CloudContext)
  const value = useMemo(() => (sources ? { ...outer, sources } : outer), [outer, sources])
  return <CloudContext.Provider value={value}>{children}</CloudContext.Provider>
}

export function useCloudSources(): CloudSources {
  return useContext(CloudContext).sources
}

export type HeldControls<T, C> = HeldView<T, C> &
  Pick<HeldSource<T, C>, "send" | "retry" | "dismiss" | "reread" | "readAfresh"> & {
    readonly held: HeldSource<T, C>
  }

type OwnPorts<T, C> = Omit<HeldPorts<T, C>, "newId">

export function useHeld<T, C = never>(
  key: string,
  ports: OwnPorts<T, C>,
): HeldControls<T, C> {
  return useControls(useOwnHeld(key, ports))
}

const sharedBy = new WeakMap<CloudSources, Map<string, unknown>>()

export function useSharedHeld<T, C = never>(
  key: string,
  ports: OwnPorts<T, C>,
): HeldControls<T, C> {
  const { sources } = useContext(CloudContext)
  const own = useOwnHeld(key, ports)
  const held = useMemo(() => {
    const shared = sharedBy.get(sources) ?? new Map<string, unknown>()
    sharedBy.set(sources, shared)
    if (!shared.has(key)) shared.set(key, own)
    return shared.get(key) as HeldSource<T, C>
  }, [sources, key, own])
  return useControls(held)
}

function useOwnHeld<T, C>(key: string, ports: OwnPorts<T, C>): HeldSource<T, C> {
  const { sources, newId } = useContext(CloudContext)
  const latest = useRef({ ports, newId })
  latest.current = { ports, newId }
  const canChange = ports.change !== undefined
  const canFollow = ports.follow !== undefined
  return useMemo(() => {
    void key
    void sources
    const first = latest.current.ports
    return heldSource<T, C>({
      read: first.read,
      ...(canChange && first.change ? { change: first.change } : {}),
      ...(canFollow && first.follow ? { follow: first.follow } : {}),
      newId: () => latest.current.newId(),
    })
  }, [key, sources, canChange, canFollow])
}

function useControls<T, C>(held: HeldSource<T, C>): HeldControls<T, C> {
  useEffect(() => held.open(), [held])
  const view = useSyncExternalStore(held.subscribe, held.view)
  const { send, retry, dismiss, reread, readAfresh } = held
  return useMemo(
    () => ({ ...view, send, retry, dismiss, reread, readAfresh, held }),
    [view, send, retry, dismiss, reread, readAfresh, held],
  )
}
