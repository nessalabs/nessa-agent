export interface RegisteredPlugin {
  readonly id: string
  readonly kind: "native" | "app"
}

export class WidgetRegistryError extends Error {
  constructor(readonly duplicates: readonly string[]) {
    super(`Two widget plugins share an id: ${duplicates.join(", ")}`)
    this.name = "WidgetRegistryError"
  }
}

export type RegisterOutcome =
  | { readonly kind: "registered" }
  | { readonly kind: "refused"; readonly reason: "duplicate-id" }

export type UnregisterOutcome =
  | { readonly kind: "unregistered" }
  | { readonly kind: "refused"; readonly reason: "unknown-id" | "native" }

export interface WidgetRegistry<Plugin extends RegisteredPlugin> {
  plugin(id: string): Plugin | undefined
  natives(): readonly Extract<Plugin, { kind: "native" }>[]
  register(plugin: Extract<Plugin, { kind: "app" }>): RegisterOutcome
  unregister(id: string): UnregisterOutcome
  subscribe(listener: () => void): () => void
}

export function createWidgetRegistry<Plugin extends RegisteredPlugin>(
  natives: readonly Extract<Plugin, { kind: "native" }>[],
): WidgetRegistry<Plugin> {
  const plugins = new Map<string, Plugin>()
  const duplicates = new Set<string>()
  for (const plugin of natives) {
    if (plugins.has(plugin.id)) duplicates.add(plugin.id)
    plugins.set(plugin.id, plugin)
  }
  if (duplicates.size > 0) throw new WidgetRegistryError([...duplicates])
  const nativeList = Object.freeze([...natives])
  const listeners = new Set<() => void>()
  const changed = () => {
    for (const listener of [...listeners]) listener()
  }
  return {
    plugin: (id) => plugins.get(id),
    natives: () => nativeList,
    register: (plugin) => {
      if (plugins.has(plugin.id)) return { kind: "refused", reason: "duplicate-id" }
      plugins.set(plugin.id, plugin)
      changed()
      return { kind: "registered" }
    },
    unregister: (id) => {
      const plugin = plugins.get(id)
      if (!plugin) return { kind: "refused", reason: "unknown-id" }
      if (plugin.kind === "native") return { kind: "refused", reason: "native" }
      plugins.delete(id)
      changed()
      return { kind: "unregistered" }
    },
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}
