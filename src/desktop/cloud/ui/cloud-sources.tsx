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
  Pick<HeldSource<T, C>, "send" | "retry" | "dismiss" | "reread">

export function useHeld<T, C = never>(
  key: string,
  ports: Omit<HeldPorts<T, C>, "newId">,
): HeldControls<T, C> {
  const { sources, newId } = useContext(CloudContext)
  const latest = useRef({ ports, newId })
  latest.current = { ports, newId }
  const canChange = ports.change !== undefined
  const canFollow = ports.follow !== undefined
  const held = useMemo(() => {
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
  useEffect(() => held.open(), [held])
  const view = useSyncExternalStore(held.subscribe, held.view)
  const { send, retry, dismiss, reread } = held
  return useMemo(
    () => ({ ...view, send, retry, dismiss, reread }),
    [view, send, retry, dismiss, reread],
  )
}
