import type { ConnectionState } from "../application/managed-session.js"
import type { NessaClientConnectOptions } from "../application/options.js"
import { clientGroups, type ClientGroups } from "../presentation/client-groups.js"
import { GatewayClient } from "../presentation/gateway-client.js"
import { establishManagedSession } from "./session.js"

type Established = Awaited<ReturnType<typeof establishManagedSession>>

export type ConnectedClient = ClientGroups & {
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
  onClose(handler: (error: Error) => void): () => void
  close(): void
}

export async function connectClient(
  options: NessaClientConnectOptions,
): Promise<ConnectedClient> {
  const { managed, requester } = await establishManagedSession(options)
  return Object.freeze({
    ...clientGroups(requester),
    get connectionState() {
      return managed.state
    },
    onConnectionStateChange: (handler: (state: ConnectionState) => void) =>
      managed.onState(handler),
    onClose: (handler: (error: Error) => void) => managed.onClose(handler),
    close: () => managed.close(),
  })
}

export class SurfaceClient extends GatewayClient {
  readonly calls: ClientGroups

  protected constructor({ managed, requester, ...host }: Established) {
    super(managed, host)
    this.calls = clientGroups(requester)
  }
}
