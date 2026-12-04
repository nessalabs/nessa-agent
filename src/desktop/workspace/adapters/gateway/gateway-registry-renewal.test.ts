import { describe, expect, it, vi } from "vitest"
import type { PersistedRemoteGateway } from "../../model/gateway-id"
import { inMemoryGatewayCredentialStore } from "../storage/gateway-store"
import {
  createGatewayRegistry,
  type RemoteClient,
  type RemoteClientConnector,
} from "./gateway-registry-adapter"
import { hostedCredential, hostedTokensOf } from "./hosted-credential"

function client(gatewayId: string): RemoteClient {
  return {
    productSession: { gatewayId },
    connectionState: { status: "connected" },
    onConnectionStateChange: () => () => {},
    on: () => () => {},
    onClose: () => () => {},
    close: vi.fn(),
  } as unknown as RemoteClient
}

function registryWith(connectRemote: RemoteClientConnector) {
  let saved: readonly PersistedRemoteGateway[] = []
  const credentialStore = inMemoryGatewayCredentialStore()
  const registry = createGatewayRegistry({
    local: {
      label: "This Mac",
      url: "local",
      workspace: {} as never,
      terminals: {} as never,
      channels: {} as never,
    },
    store: { read: () => saved, write: (next) => (saved = [...next]) },
    credentialStore,
    now: () => 1000,
    after: () => () => {},
    connectRemote,
  })
  return { registry, credentialStore }
}

const first = hostedCredential({ idToken: "a.b.c", expiresAt: 2000, refreshToken: "r1" })
const renewed = hostedCredential({
  idToken: "d.e.f",
  expiresAt: 3000,
  refreshToken: "r2",
})

describe("a renewed gateway credential (hosted sign-in)", () => {
  it("is what the registry keeps, whether it came before or after the gateway was saved", async () => {
    let renew: ((next: string | null) => void) | undefined
    const connectRemote = vi.fn<RemoteClientConnector>(async (params) => {
      renew = params.saveCredential
      // Renewed while the gateway is being added.
      params.saveCredential?.(renewed)
      return client("gw-team")
    })
    const { registry, credentialStore } = registryWith(connectRemote)
    const added = await registry.add({
      label: "team",
      url: "wss://team.example.com/",
      credential: first,
    })
    expect(credentialStore.read(added.gatewayId)).toBe(renewed)
    const later = hostedCredential({ idToken: "g.h.i", expiresAt: 4000 })
    renew?.(later)
    expect(credentialStore.read(added.gatewayId)).toBe(later)
    // The provider ended the sign-in: the credential is forgotten.
    renew?.(null)
    expect(credentialStore.read(added.gatewayId)).toBeNull()
    // A renewal still in flight when the gateway is removed is not kept.
    renew?.(renewed)
    await registry.remove(added.gatewayId)
    renew?.(later)
    expect(credentialStore.read(added.gatewayId)).toBeNull()
    registry.dispose()
  })

  it("reads back only a hosted credential's tokens", () => {
    expect(hostedTokensOf(first)).toEqual({
      idToken: "a.b.c",
      expiresAt: 2000,
      refreshToken: "r1",
    })
    expect(hostedTokensOf("plain-token")).toBeUndefined()
    expect(hostedTokensOf("nessa-hosted:{}")).toBeUndefined()
  })
})
