import type { ConnectionState } from "../application/managed-session.js"
import type { NessaClientConnectOptions } from "../application/options.js"
import { clientChat, type ClientChat } from "../application/client-chat.js"
import { clientFiles, type ClientFiles } from "../application/client-files.js"
import { clientGroups, type ClientGroups } from "../presentation/client-groups.js"
import { GatewayClient } from "../presentation/gateway-client.js"
import { systemClock } from "../transport/system-clock.js"
import { establishManagedSession } from "./session.js"

type Established = Awaited<ReturnType<typeof establishManagedSession>>

const besideTheSocket = ({ requester, upload, resources }: Established): ClientFiles =>
  clientFiles({
    upload,
    resources,
    readRange: (range, options) => requester.request("artifact.read", range, options),
    clock: systemClock,
  })

export type ConnectedClient = ClientGroups & {
  readonly files: ClientFiles
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
  onClose(handler: (error: Error) => void): () => void
  close(): void
}

export async function connectClient(
  options: NessaClientConnectOptions,
): Promise<ConnectedClient> {
  const established = await establishManagedSession(options)
  const { managed, requester } = established
  return Object.freeze({
    ...clientGroups(requester),
    files: besideTheSocket(established),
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
  readonly chat: ClientChat
  readonly files: ClientFiles

  protected constructor(established: Established) {
    const { managed, requester, requestTimeoutMs, ...host } = established
    super(managed, host)
    this.calls = clientGroups(requester)
    this.chat = clientChat(requester, requestTimeoutMs)
    this.files = besideTheSocket(established)
  }
}
