import { createContext, useCallback, useContext, useSyncExternalStore } from "react"
import type { ReactNode } from "react"
import type {
  DesktopWidgetRegistry,
  NativeWidgetPlugin,
  WidgetPlugin,
} from "../../ui/plugin"

const RegistryContext = createContext<DesktopWidgetRegistry | null>(null)

export function WidgetRegistryProvider({
  registry,
  children,
}: {
  registry: DesktopWidgetRegistry
  children: ReactNode
}) {
  return <RegistryContext.Provider value={registry}>{children}</RegistryContext.Provider>
}

const unsubscribed = () => () => {}
const noNatives: readonly NativeWidgetPlugin[] = []

export function useWidgetPlugin(id: string): WidgetPlugin | undefined {
  const registry = useContext(RegistryContext)
  const read = useCallback(() => registry?.plugin(id), [registry, id])
  return useSyncExternalStore(registry ? registry.subscribe : unsubscribed, read, read)
}

export function useNativePlugins(): readonly NativeWidgetPlugin[] {
  const registry = useContext(RegistryContext)
  if (!registry) return noNatives
  return registry.natives()
}
