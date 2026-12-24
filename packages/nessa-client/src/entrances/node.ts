import process from "node:process"
import type { NessaClientConnectOptions } from "../application/options.js"
import { LocalFileCredentialSource } from "../transport/local-credential-source.js"
import { nodeGatewayEndpointSource } from "../transport/local-gateway-endpoint.js"
import { connectClient, type ConnectedClient } from "./connected-client.js"

export * from "../index.js"
export { LocalFileCredentialSource }

/** Connect and authenticate, then answer with every call by topic, finding the local
 * gateway when `url` is omitted, and reading its assigned private credential file when `auth` is.
 * @param options - Caller metadata, credentials, and optional connection tuning.
 * @returns The groups, such as `sessions` and `projects`, and the connection's state.
 * @throws StageConfigError for invalid options, NessaProtocolCompatibilityError for
 * incompatible versions, or an RPC/transport error when setup fails. */
export const connect = (options: NessaClientConnectOptions): Promise<ConnectedClient> =>
  connectClient(withLocalSources(options))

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
