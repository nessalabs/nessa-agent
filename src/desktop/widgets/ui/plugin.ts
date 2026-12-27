import type { ComponentType } from "react"
import type { McpAppPorts } from "../app/application/ports"
import type { WidgetRegistry } from "../application/registry"
import type { WidgetRef } from "../model/widget-ref"
import type {
  HostContext,
  OpenPlace,
  WidgetPlace,
  WidgetState,
} from "../model/widget-state"

export interface WidgetHost {
  open(place: OpenPlace): void
  close(): void
  openWidget(widget: WidgetRef, place: OpenPlace): void
  openSession?(sessionId: string): void
  onEscape(stepBack: () => void): () => void
  crumb?(step: WidgetCrumb | null): void
}

export interface WidgetCrumb {
  readonly label: string
  readonly back: () => void
}

export interface WidgetViewProps {
  readonly id: string
  readonly place: WidgetPlace
  readonly host: WidgetHost
  readonly context: HostContext
}

export interface SessionAccessoryProps {
  readonly sessionId: string
  readonly openWidget: (widget: WidgetRef, place: OpenPlace) => void
}

export interface NativeWidgetPlugin {
  readonly kind: "native"
  readonly id: string
  readonly name: string
  readonly useWidget: (id: string) => WidgetState
  readonly views: {
    readonly panel: ComponentType<WidgetViewProps>
    readonly inline?: ComponentType<WidgetViewProps>
    readonly window?: ComponentType<WidgetViewProps>
  }
  readonly readsHostSize?: true
  readonly SessionAccessory?: ComponentType<SessionAccessoryProps>
}

export function readsHostSize(plugin: WidgetPlugin | undefined): boolean {
  if (plugin?.kind === "app") return true
  return plugin?.readsHostSize === true
}

export interface AppWidgetPlugin {
  readonly kind: "app"
  readonly id: string
  readonly name: string
  readonly server: string
  readonly ports: McpAppPorts
}

export type WidgetPlugin = NativeWidgetPlugin | AppWidgetPlugin

export type DesktopWidgetRegistry = WidgetRegistry<WidgetPlugin>
