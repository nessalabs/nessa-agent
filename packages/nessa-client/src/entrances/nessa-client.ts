import type { NessaClientConnectOptions } from "../application/options.js"
import { GatewayClient } from "../presentation/gateway-client.js"
import { establishManagedSession } from "./session.js"

export class NessaClient extends GatewayClient {
  static readonly defaultUrl = "ws://127.0.0.1:7421"

  static async connect(options: NessaClientConnectOptions): Promise<NessaClient> {
    const { managed, ...host } = await establishManagedSession(
      options,
      NessaClient.defaultUrl,
    )
    return new NessaClient(managed, host)
  }
}
