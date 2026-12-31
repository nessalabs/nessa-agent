export type {
  ClientInfo,
  ClientRole,
  EventFrame,
  GatewayError,
  ReqFrame,
  ResFrame,
  ShortcutArgs,
  ShortcutBinding,
  ShortcutsDocument,
  SurfaceInfo,
} from "../generated/protocol.js"

import type { EventFrame, ReqFrame, ResFrame } from "../generated/protocol.js"

export type Frame = ReqFrame | ResFrame | EventFrame

export type { ConnectionReady, ConnectionChallenge } from "./product-types.js"

export type ClientEventMap = {
  "connection.challenged": import("./product-types.js").ConnectionChallenge
  "reviews.waitingChanged": import("../generated/product.js").PermissionReviewWaiting
  "pairings.waitingChanged": import("../generated/product.js").PairingWaiting
  "window.asked": import("../generated/product.js").WindowAsk
  "window.screenAsked": import("../generated/product.js").ScreenAsk
  "window.screenEnded": import("../generated/product.js").ScreenEnded
  "terminals.outputAdded": import("../generated/product.js").TerminalOutput
  "terminals.listChanged": import("../generated/product.js").TerminalListed
  "projects.ruleChanged": import("../generated/product.js").RuleChanged
  "window.agentTabsChanged": import("../generated/product.js").BrowserAgentChanged
  "remoteGateways.listChanged": import("../generated/product.js").RemoteGatewaysChanged
  "handovers.listChanged": import("../generated/product.js").HandoversChanged
}
