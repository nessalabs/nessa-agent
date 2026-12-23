import type { NessaClientConnectOptions } from "../application/options.js"
import { GatewayClient } from "../presentation/gateway-client.js"
import type { GuestReachOptions as ReachOptions } from "../presentation/guest-reach.js"
import { guestReachThrough } from "./guest-reach.js"
import { defaultUrl, establishManagedSession } from "./session.js"

/** The client for any host. It reads no local files: pass a URL and a credential, or a source for each. */
export class NessaClient extends GatewayClient {
  /** The development gateway's address, used when nothing names one. Other stages require a URL. */
  static readonly defaultUrl = defaultUrl

  /** Validate options, authenticate, and resolve only when a session is ready.
   * Product setup retries eligible transient failures according to config.retry.
   * Authentication and version rejection stop immediately.
   * @param options - Profile, caller metadata, credentials, and optional connection tuning.
   * @returns A connected client that owns its transport and recovery lifecycle.
   * @throws StageConfigError for invalid options, NessaProtocolCompatibilityError for
   * incompatible versions, or an RPC/transport error when setup fails. */
  static async connect(options: NessaClientConnectOptions): Promise<NessaClient> {
    const { managed, ...host } = await establishManagedSession(options)
    return new NessaClient(managed, host)
  }
}

export type GuestReachOptions = ReachOptions<NessaClient>

export const { guestReaches, guestReachPorts } = guestReachThrough(NessaClient.connect)
