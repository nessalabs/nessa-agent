import type { CloudBox, CloudBoxListing, CloudKind } from "../model/cloud-box"
import type { CloudBoxMetadata, GatewaySnapshot } from "../model/gateway-id"

export type { CloudKind } from "../model/cloud-box"

export type GatewayRegistryFailure =
  | "invalid-url"
  | "invalid-label"
  | "invalid-credential"
  | "connect-failed"
  | "auth-refused"
  | "not-found"
  | "cannot-remove-local"
  | "offline"
  | "cancelled"
  | "said-on-row"

export class GatewayRegistryError extends Error {
  constructor(
    readonly reason: GatewayRegistryFailure,
    message?: string,
    options?: ErrorOptions,
  ) {
    super(message ?? `Gateway registry error: ${reason}`, options)
    this.name = "GatewayRegistryError"
  }
}

export interface AddGatewayInput {
  readonly label: string
  readonly url: string
  readonly credential: string
  readonly cloudBox?: CloudBoxMetadata
  readonly wanted?: () => boolean
}

export interface SshGatewayInput {
  readonly gatewayId: string
  readonly alias: string
  readonly registrationId: string
  readonly url: string
  readonly credential: string
}

export interface CloudBoxesPort {
  list(): Promise<CloudBoxListing>
  tryAgain(box: CloudBox): Promise<void>
  delete(boxId: string): Promise<void>
  takeOffTheList(boxId: string): Promise<void>
}

export interface GatewayRegistryPort {
  list(): readonly GatewaySnapshot[]
  organizations?(): readonly GatewaySnapshot[]
  subscribe(listener: (gateways: readonly GatewaySnapshot[]) => void): () => void
  add(input: AddGatewayInput): Promise<GatewaySnapshot>
  syncSshHosts?(hosts: readonly SshGatewayInput[]): void
  rename(gatewayId: string, label: string): void
  remove(gatewayId: string): Promise<void>
  reconnect(gatewayId: string): void
  updateEndpoint?(gatewayId: string, url: string): void
  wake?(gatewayId: string): Promise<void>
  ensureCloudBox?(cloud: CloudKind): Promise<GatewaySnapshot>
  readonly cloudBoxes?: CloudBoxesPort
  sleepCloudBox?(gatewayId: string): Promise<void>
  deleteCloudBox?(gatewayId: string): Promise<void>
  openPreview?(
    gatewayId: string,
    conversationId: string,
    port: number,
  ): Promise<{ endpoint: string; ticket: string }>
  dispose(): void
}
