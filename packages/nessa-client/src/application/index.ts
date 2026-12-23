/**
 * Application layer — connect flow and session policy.
 *
 * Orchestrates the handshake sequence (challenge → connect) on top of
 * transport. No React, no UI — just use-case steps the server expects.
 *
 * ```
 * waitForConnectChallenge(session)
 *      │
 *      ▼
 * runProductHandshake(session, options) ──► ProductSessionReady
 * ```
 */
export type { EventHandler, NessaClientEvents } from "./events.js"
export type { NessaClientConnectOptions, ProductConnectOptions } from "./options.js"
export {
  NessaEndpointDiscoveryError,
  type GatewayEndpointContext,
  type GatewayEndpointSource,
} from "../ports/gateway-endpoint.js"
export {
  resolveConnectOptions,
  type ResolvedProductConnectOptions,
  type ResolvedConnectOptions,
} from "./resolve-options.js"
export { isLoopbackWebSocketUrl } from "../domain/loopback-url.js"
export { NessaRpcError } from "../ports/rpc-error.js"
export { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
export {
  isStage,
  stageAllowsDefaultUrl,
  StageConfigError,
  STAGES,
  Stage,
} from "../domain/stage.js"

export { NessaProtocolCompatibilityError } from "./protocol-compatibility-error.js"

export type { ProductConnectRetryOptions } from "./connect-retry.js"
export { RetryableConnectError } from "../ports/retryable-connect-error.js"

export { NessaClientConfig, type NessaClientConfigOptions } from "./client-config.js"
