import type { NessaClientConnectOptions } from "../application/options.js"
import type { GuestReachOptions as ReachOptions } from "../presentation/guest-reach.js"
import { connectClient, SurfaceClient, type ConnectedClient } from "./connected-client.js"
import { guestReachThrough } from "./guest-reach.js"
import { defaultUrl, establishManagedSession } from "./session.js"

/** The client for any host. It reads no local files: pass a URL and a credential, or a source for each. */
export class NessaClient extends SurfaceClient {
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
    return new NessaClient(await establishManagedSession(options))
  }
}

/** Connect and authenticate, then answer with every call by topic.
 * @param options - Caller metadata, credentials, and optional connection tuning.
 * @returns The groups, such as `sessions` and `projects`, and the connection's state.
 * @throws StageConfigError for invalid options, NessaProtocolCompatibilityError for
 * incompatible versions, or an RPC/transport error when setup fails. */
export const connect = (options: NessaClientConnectOptions): Promise<ConnectedClient> =>
  connectClient(options)

export type GuestReachOptions = ReachOptions<NessaClient>

export const { guestReaches, guestReachPorts } = guestReachThrough(NessaClient.connect)
