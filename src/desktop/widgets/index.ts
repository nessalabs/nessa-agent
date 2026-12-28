export type { WidgetRef } from "./model/widget-ref"
export { sameWidget } from "./model/widget-ref"
export type {
  HostContext,
  OpenPlace,
  WidgetAnswer,
  WidgetPlace,
  WidgetState,
} from "./model/widget-state"
export { offersWindow, widgetOrigin, widgetTitle } from "./model/host-table"
export {
  createWidgetRegistry,
  WidgetRegistryError,
  type RegisterOutcome,
  type UnregisterOutcome,
} from "./application/registry"
export { escapeStack, type EscapeStack } from "./application/escape-stack"
export type {
  AppWidgetPlugin,
  DesktopWidgetRegistry,
  NativeWidgetPlugin,
  SessionAccessoryProps,
  WidgetCrumb,
  WidgetHost,
  WidgetPlugin,
  WidgetViewProps,
} from "./ui/plugin"
export {
  useNativePlugins,
  WidgetRegistryProvider,
} from "./adapters/react/registry-context"
export { offeredBy, WidgetAnswerOf } from "./ui/widget-answer"
export { WidgetBody, widgetBodyAttribute } from "./ui/widget-body"
export { InlineWidget } from "./ui/inline-widget"
export type { McpAppPorts, SandboxOrigin, Timers } from "./app/application/ports"
export { readPageContext } from "./app/adapters/dom/page-context"
export { platformFor, sandboxFor } from "./app/adapters/dom/sandbox-origin"
export { appGateway } from "./app/adapters/gateway/app-gateway"
export { gatewayApps, type GatewayApps } from "./app/adapters/gateway/gateway-apps"
export { appPluginId, isAppPluginId } from "./app/model/app-ref"
export { appPlugin } from "./app/ui/app-plugin"
export { LazyAppView } from "./app/ui/lazy-app-view"
export { useHostContext } from "./adapters/dom/host-context"
export type {
  CallRead,
  McpAppCalls,
  McpAppServer,
  ServerAnswer,
} from "./app/application/ports"
export type { JsonObject } from "./app/model/json-rpc"
