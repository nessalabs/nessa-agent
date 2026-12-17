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

const first = hostedCredential({ token: "a.b.c", expiresAt: 2000, refreshToken: "r1" })
const renewed = hostedCredential({
  token: "d.e.f",
  expiresAt: 3000,
  refreshToken: "r2",
})

describe("a renewed gateway credential (hosted sign-in)", () => {
  it("is what the registry keeps, whether it came before or after the gateway was saved", async () => {
    let renew: ((next: string | null) => void) | undefined
    const connectRemote = vi.fn<RemoteClientConnector>(async (params) => {
      renew = params.saveCredential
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
    const later = hostedCredential({ token: "g.h.i", expiresAt: 4000 })
    renew?.(later)
    expect(credentialStore.read(added.gatewayId)).toBe(later)
    renew?.(null)
    expect(credentialStore.read(added.gatewayId)).toBeNull()
    renew?.(renewed)
    await registry.remove(added.gatewayId)
    renew?.(later)
    expect(credentialStore.read(added.gatewayId)).toBeNull()
    registry.dispose()
  })

  it("is never read or written by a connection of the entry its gateway replaced", async () => {
    const renewals: Array<(next: string | null) => void> = []
    const loads: Array<() => string | undefined> = []
    const connectRemote = vi.fn<RemoteClientConnector>(async (params) => {
      if (params.saveCredential) renewals.push(params.saveCredential)
      if (params.loadCredential) loads.push(params.loadCredential)
      return client("gw-team")
    })
    const { registry, credentialStore } = registryWith(connectRemote)
    const accountA = hostedCredential({ token: "a.a.a", expiresAt: 2000 })
    const accountB = hostedCredential({ token: "b.b.b", expiresAt: 2000 })
    await registry.add({
      label: "team",
      url: "wss://team.example.com/",
      credential: accountA,
    })
    const fromA = renewals.length
    const loadsFromA = loads.length
    expect(loads.at(-1)?.()).toBe(accountA)
    await registry.add({
      label: "team",
      url: "wss://team.example.com/",
      credential: accountB,
    })
    expect(credentialStore.read("gw-team")).toBe(accountB)
    for (const renew of renewals.slice(0, fromA)) {
      renew(hostedCredential({ token: "a.late.renewal", expiresAt: 5000 }))
      expect(credentialStore.read("gw-team")).toBe(accountB)
      renew(null)
      expect(credentialStore.read("gw-team")).toBe(accountB)
    }
    for (const load of loads.slice(0, loadsFromA)) expect(load()).toBeUndefined()
    expect(loads.at(-1)?.()).toBe(accountB)
    const fromB = renewals.at(-1)
    const renewedB = hostedCredential({ token: "b.renewed.b", expiresAt: 6000 })
    fromB?.(renewedB)
    expect(credentialStore.read("gw-team")).toBe(renewedB)
    registry.dispose()
  })

  it("is not kept when the sign-in that asked for it was abandoned while connecting", async () => {
    let wanted = true
    const closes: Array<ReturnType<typeof vi.fn>> = []
    const connectRemote = vi.fn<RemoteClientConnector>(async () => {
      const made = client("gw-team")
      closes.push(made.close as ReturnType<typeof vi.fn>)
      return made
    })
    const { registry, credentialStore } = registryWith(connectRemote)
    const accountA = hostedCredential({ token: "a.a.a", expiresAt: 2000 })
    const accountB = hostedCredential({ token: "b.b.b", expiresAt: 2000 })
    await registry.add({
      label: "team",
      url: "wss://team.example.com/",
      credential: accountA,
    })
    connectRemote.mockImplementationOnce(async () => {
      wanted = false
      const made = client("gw-team")
      closes.push(made.close as ReturnType<typeof vi.fn>)
      return made
    })
    await expect(
      registry.add({
        label: "team",
        url: "wss://team.example.com/",
        credential: accountB,
        wanted: () => wanted,
      }),
    ).rejects.toMatchObject({ reason: "cancelled" })
    await Promise.resolve()
    expect(credentialStore.read("gw-team")).toBe(accountA)
    expect(closes.at(-1)).toHaveBeenCalled()
    expect(closes[0]).not.toHaveBeenCalled()
    registry.dispose()
  })

  it("is asked for only with the asking attempt's fence wherever an attempt adds a gateway", () => {
    const sources = import.meta.glob("../../../**/ui/**/*.tsx", {
      query: "?raw",
      import: "default",
      eager: true,
    }) as Record<string, string>
    const adding = Object.entries(sources).filter(
      ([file, source]) => !file.endsWith(".test.tsx") && source.includes("registry.add("),
    )
    expect(adding.length).toBeGreaterThan(0)
    for (const [file, source] of adding) {
      expect(source, file).toContain("attempt.step(")
      const calls = source.split("registry.add(").slice(1)
      for (const call of calls)
        expect(call.slice(0, call.indexOf("})")), file).toContain("wanted: attempt.live")
    }
  })

  it("reads back only a hosted credential's tokens", () => {
    expect(hostedTokensOf(first)).toEqual({
      token: "a.b.c",
      expiresAt: 2000,
      refreshToken: "r1",
    })
    expect(hostedTokensOf("plain-token")).toBeUndefined()
    expect(hostedTokensOf("nessa-hosted:{}")).toBeUndefined()
  })
})

describe("organizations", () => {
  it("are the remote gateways joined with a hosted sign-in, retained after credential expiry until removed", async () => {
    let renew: ((next: string | null) => void) | undefined
    const connectRemote = vi.fn<RemoteClientConnector>(async (params) => {
      if (params.url.includes("team")) renew = params.saveCredential
      return client(params.url.includes("team") ? "gw-team" : "gw-box")
    })
    const { registry, credentialStore } = registryWith(connectRemote)
    const team = await registry.add({
      label: "team",
      url: "wss://team.example.com/",
      credential: first,
    })
    await registry.add({
      label: "box",
      url: "wss://box.example.com/",
      credential: "plain",
    })
    expect(registry.organizations().map((each) => each.gatewayId)).toEqual([
      team.gatewayId,
    ])
    renew?.(null)
    expect(credentialStore.read(team.gatewayId)).toBeNull()
    expect(registry.organizations().map((each) => each.gatewayId)).toEqual([
      team.gatewayId,
    ])
    await registry.remove(team.gatewayId)
    expect(registry.organizations()).toEqual([])
    registry.dispose()
  })
})
