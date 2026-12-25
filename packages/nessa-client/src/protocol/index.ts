/**
 * Protocol layer — typed wire frames aligned with `protocol/schemas/v1/`.
 *
 * Decode incoming JSON once at the boundary; handlers work with typed frames,
 * not untyped `JSON.parse` results.
 *
 * ```
 * WebSocket text
 *      │
 *      ▼
 * parseWireMessage ──► Frame
 *      │
 *      ├── event  → application event bus
 *      └── res    → transport request registry
 * ```
 */
export type {
  ClientEventMap,
  ClientInfo,
  ClientRole,
  EventFrame,
  Frame,
  GatewayError,
  ReqFrame,
  ResFrame,
  ShortcutArgs,
  ShortcutBinding,
  ShortcutsDocument,
  SurfaceInfo,
  ConnectionReady,
  ConnectionChallenge,
} from "./types.js"

export { isEventFrame, isResponseFrame, parseWireMessage } from "./decode.js"
export { ProductEvent, ProductMethod } from "./product-types.js"
export { encodeWireMessage } from "./encode.js"
