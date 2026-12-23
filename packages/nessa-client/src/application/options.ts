import type { CredentialSource } from "../ports/credential-source.js"
import type { NessaClientConfig } from "./client-config.js"
import type { ClientInfo, ClientRole, SurfaceInfo } from "../protocol/index.js"
import type { Stage } from "../domain/stage.js"
import type { GatewayEndpointSource } from "../ports/gateway-endpoint.js"

/** Options for establishing a Nessa Client API session. */
export type CommonConnectOptions = {
  /**
   * Deployment stage, default dev. Product credentials are always required.
   * In dev, URL falls back to loopback when endpoint publication is unavailable.
   * Other stages require either a verified publication or an explicit URL;
   * non-loopback URLs outside dev require wss. Authentication is required in every stage.
   */
  stage?: Stage
  /** Gateway WebSocket URL. Explicit values bypass discovery. Product sessions use the /session endpoint. */
  url?: string
  /**
   * Trusted local endpoint publication source. Used only when `url` is omitted,
   * before credential loading, and consulted again for each retry or reconnect.
   * `@nessa/client/node` supplies one that finds the local gateway; other hosts
   * inject their own.
   */
  endpointSource?: GatewayEndpointSource
  /** Caller role metadata; does not confer authorization. */
  role: ClientRole
  /**
   * Surface the handshake sends (`kind` and `instance`). Identity and
   * permissions come from the credential; this only tells connections apart.
   */
  surface: SurfaceInfo
  /** Caller metadata. The handshake sends its id; other fields describe the local host. */
  client: ClientInfo
  /** Minimum accepted protocol version. Default 1. */
  minProtocol?: number
  /** Maximum accepted protocol version. Default 1. */
  maxProtocol?: number
  /** Validated retry and timeout settings. Omit for sensible defaults. */
  config?: NessaClientConfig
}

/**
 * Mandatory-authentication product profile served at `/session`.
 * Connection setup retries transient transport failures up to three attempts by default,
 * with a fresh socket/challenge each time. Authentication and protocol rejection
 * are not retried. Established-session RPCs are never automatically replayed.
 */
export type ProductConnectOptions = CommonConnectOptions & {
  profile?: "product"
  /** Require recovered transports to report the gateway ID from the first authenticated handshake. Defaults to false. */
  pinGatewayIdentity?: boolean
  /**
   * Explicit evidence is sent only in `session.authenticate`. Browser cookies use
   * `/browser/session` over WSS, or numeric-loopback WS in dev/CI, and never load
   * a native credential source.
   */
  auth?: { credential: string } | { browserCookie: true }
  /** Where the host keeps its credential. `@nessa/client/node` reads the assigned private surface file. */
  credentialSource?: CredentialSource
}

/** Options for establishing an authenticated gateway session. */
export type NessaClientConnectOptions = ProductConnectOptions
