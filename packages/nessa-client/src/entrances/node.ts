import process from "node:process"
import type { NessaClientConnectOptions } from "../application/options.js"
import { GatewayClient } from "../presentation/gateway-client.js"
import type { GuestReachOptions as ReachOptions } from "../presentation/guest-reach.js"
import { LocalFileCredentialSource } from "../transport/local-credential-source.js"
import { nodeGatewayEndpointSource } from "../transport/local-gateway-endpoint.js"
import { guestReachThrough } from "./guest-reach.js"
import { defaultUrl, establishManagedSession } from "./session.js"

export * from "../index.js"
export { LocalFileCredentialSource }

/** The client for Node. It finds the local gateway when `url` is omitted, and reads its assigned private credential file when `auth` is. */
export class NessaClient extends GatewayClient {
  /** The development gateway's address, used when no local gateway is published. Other stages require a URL. */
  static readonly defaultUrl = defaultUrl

  /** Validate options, authenticate, and resolve only when a session is ready.
   * Product setup retries eligible transient failures according to config.retry.
   * Authentication and version rejection stop immediately.
   * @param options - Profile, caller metadata, credentials, and optional connection tuning.
   * @returns A connected client that owns its transport and recovery lifecycle.
   * @throws StageConfigError for invalid options, NessaProtocolCompatibilityError for
   * incompatible versions, or an RPC/transport error when setup fails. */
  static async connect(options: NessaClientConnectOptions): Promise<NessaClient> {
    const { managed, ...host } = await establishManagedSession(withLocalSources(options))
    return new NessaClient(managed, host)
  }
}

export type GuestReachOptions = ReachOptions<NessaClient>

export const { guestReaches, guestReachPorts } = guestReachThrough(NessaClient.connect)

function withLocalSources(options: NessaClientConnectOptions): NessaClientConnectOptions {
  const namespace = {
    home: process.platform === "win32" ? process.env.USERPROFILE : process.env.HOME,
    dataDir: process.env.NESSA_DATA_DIR,
    instance: process.env.NESSA_INSTANCE,
    uid: process.getuid?.(),
  }
  return {
    ...options,
    endpointSource: options.endpointSource ?? nodeGatewayEndpointSource(namespace),
    credentialSource:
      options.credentialSource ?? new LocalFileCredentialSource(namespace),
  }
}
