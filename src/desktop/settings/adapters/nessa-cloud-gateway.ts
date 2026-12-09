import type { NessaCloudApi, NessaCloudProvider, NessaCloudStatus } from "@nessa/client"

export interface NessaCloudClient {
  readonly nessaCloud?: NessaCloudApi
}

function requireNessaCloud(client: NessaCloudClient): NessaCloudApi {
  if (!client.nessaCloud) {
    throw new Error("Nessa Cloud unavailable")
  }
  return client.nessaCloud
}

export interface NessaCloudGateway {
  read(): Promise<NessaCloudStatus>
  signIn(provider?: NessaCloudProvider): Promise<NessaCloudStatus>
  cancelSignIn(): Promise<NessaCloudStatus>
  disconnect(): Promise<NessaCloudStatus>
  open(url: string): void
  readonly pollMs: number
}

export function nessaCloudGateway(
  connected: () => Promise<NessaCloudClient>,
  open: (url: string) => void,
  pollMs = 2000,
): NessaCloudGateway {
  return {
    read: async () => requireNessaCloud(await connected()).status(),
    signIn: async (provider) =>
      requireNessaCloud(await connected()).signIn(provider ? { provider } : undefined),
    cancelSignIn: async () => requireNessaCloud(await connected()).cancelSignIn(),
    disconnect: async () => requireNessaCloud(await connected()).disconnect(),
    open,
    pollMs,
  }
}
