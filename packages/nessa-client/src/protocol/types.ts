/**
 * Wire types generated from `protocol/schemas/v1/`.
 * Regenerate: `pnpm protocol:generate`
 */
export type {
  ClientInfo,
  ClientRole,
  EventFrame,
  GatewayError,
  ReqFrame,
  ResFrame,
  Scope,
  ShortcutAction,
  ShortcutArgs,
  ShortcutBinding,
  ShortcutScope,
  ShortcutSurface,
  ShortcutsDocument,
  SurfaceInfo,
} from "../generated/protocol.js"

import type { EventFrame, ReqFrame, ResFrame } from "../generated/protocol.js"

/** Any JSON message on the WebSocket. */
export type Frame = ReqFrame | ResFrame | EventFrame

export type {
  ConnectionReady,
  ConnectionAuthenticateParams,
  ConnectionChallenge,
} from "./product-types.js"
export { ProductEvent, ProductMethod } from "./product-types.js"

/** Server push events the client understands today. */
export type ClientEventMap = {
  "connection.challenged": import("./product-types.js").ConnectionChallenge
  "reviews.waitingChanged": import("../generated/product.js").PermissionReviewWaiting
  "pairings.waitingChanged": import("../generated/product.js").PairingWaiting
  "window.asked": import("../generated/product.js").WindowAsk
  "terminals.outputAdded": import("../generated/product.js").TerminalOutput
  "terminals.listChanged": import("../generated/product.js").TerminalListed
  "projects.ruleChanged": import("../generated/product.js").RuleChanged
  "window.agentTabsChanged": import("../generated/product.js").BrowserAgentChanged
}
