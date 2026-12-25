export type { NessaClientEvents } from "./events.js"
export type { NessaClientConnectOptions, ProductConnectOptions } from "./options.js"
export {
  NessaEndpointDiscoveryError,
  type GatewayEndpointContext,
  type GatewayEndpointSource,
} from "../ports/gateway-endpoint.js"
export { isLoopbackWebSocketUrl } from "../domain/loopback-url.js"
export { NessaRpcError } from "../ports/rpc-error.js"
export { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
export { StageConfigError, Stage } from "../domain/stage.js"

export { NessaProtocolCompatibilityError } from "./protocol-compatibility-error.js"

export { RetryableConnectError } from "../ports/retryable-connect-error.js"

export { NessaClientConfig, type NessaClientConfigOptions } from "./client-config.js"
