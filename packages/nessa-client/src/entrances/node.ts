import process from "node:process"
import type { NessaClientConnectOptions } from "../application/options.js"
import { LocalFileCredentialSource } from "../transport/local-credential-source.js"
import { nodeGatewayEndpointSource } from "../transport/local-gateway-endpoint.js"
import { NessaClient as AnyHostClient } from "./nessa-client.js"

export * from "../index.js"
export { LocalFileCredentialSource }

export class NessaClient extends AnyHostClient {
  static override connect(options: NessaClientConnectOptions): Promise<NessaClient> {
    return super.connect(withLocalSources(options))
  }
}

function withLocalSources(options: NessaClientConnectOptions): NessaClientConnectOptions {
  const namespace = {
    home: process.platform === "win32" ? process.env.USERPROFILE : process.env.HOME,
    dataDir: process.env.NESSA_DATA_DIR,
    instance: process.env.NESSA_INSTANCE,
    uid: process.getuid?.(),
  }
  return {
    ...options,
    endpointSource:
      options.url === undefined
        ? (options.endpointSource ?? nodeGatewayEndpointSource(namespace))
        : options.endpointSource,
    credentialSource:
      options.auth === undefined
        ? (options.credentialSource ?? new LocalFileCredentialSource(namespace))
        : options.credentialSource,
  }
}
