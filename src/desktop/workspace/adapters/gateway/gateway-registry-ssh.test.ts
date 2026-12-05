import { describe, expect, it, vi } from "vitest"
import type { PersistedRemoteGateway } from "../../model/gateway-id"
import { inMemoryGatewayCredentialStore } from "../storage/gateway-store"
import {
  createGatewayRegistry,
  type RemoteClient,
  type RemoteClientConnector,
} from "./gateway-registry-adapter"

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
  return { registry, saved: () => saved, credentialStore }
}

const lab = {
  gatewayId: "gw-lab",
  alias: "lab",
  registrationId: "reg-1",
  url: "ws://127.0.0.1:51234",
  credential: "tok-1",
}

describe("SSH host entries (ssh-forward.md, R41)", () => {
  it("holds an entry per host at the app's port, never saved by the window", async () => {
    const connectRemote = vi.fn<RemoteClientConnector>(async () => client("gw-lab"))
    const { registry, saved, credentialStore } = registryWith(connectRemote)
    registry.syncSshHosts([lab])
    const [, snapshot] = registry.list()
    expect(snapshot).toMatchObject({
      gatewayId: "gw-lab",
      label: "lab",
      url: "ws://127.0.0.1:51234/",
      sshHost: { alias: "lab", registrationId: "reg-1" },
    })
    await registry.remoteClient("gw-lab")
    expect(connectRemote).toHaveBeenCalledWith({
      url: "ws://127.0.0.1:51234/",
      credential: "tok-1",
    })
    expect(saved()).toEqual([])
    expect(credentialStore.read("gw-lab")).toBeNull()
    registry.dispose()
  })

  it("keeps the entry when nothing changed, and makes a new one for a new credential", async () => {
    const connectRemote = vi.fn<RemoteClientConnector>(async () => client("gw-lab"))
    const { registry } = registryWith(connectRemote)
    registry.syncSshHosts([lab])
    await registry.remoteClient("gw-lab")
    const topology = vi.fn()
    registry.onTopologyChange(topology)
    registry.syncSshHosts([lab])
    expect(topology).not.toHaveBeenCalled()
    registry.syncSshHosts([{ ...lab, credential: "tok-2" }])
    expect(topology).toHaveBeenCalled()
    await registry.remoteClient("gw-lab")
    expect(connectRemote).toHaveBeenLastCalledWith({
      url: "ws://127.0.0.1:51234/",
      credential: "tok-2",
    })
    registry.dispose()
  })

  it("forgets an SSH host's entry once the laptop gateway no longer lists it, and no other", async () => {
    const connectRemote = vi.fn<RemoteClientConnector>(async ({ url }) =>
      client(url.includes("51234") ? "gw-lab" : "gw-box"),
    )
    const { registry, saved } = registryWith(connectRemote)
    await registry.add({
      label: "Box",
      url: "wss://box.example.com",
      credential: "tok-b",
    })
    registry.syncSshHosts([lab])
    expect(registry.list().map((each) => each.gatewayId)).toEqual([
      "local",
      "gw-box",
      "gw-lab",
    ])
    registry.syncSshHosts([])
    expect(registry.list().map((each) => each.gatewayId)).toEqual(["local", "gw-box"])
    expect(saved().map((each) => each.gatewayId)).toEqual(["gw-box"])
    registry.dispose()
  })

  it("shows another gateway answering at the port as refused, which holds", async () => {
    const connectRemote = vi.fn<RemoteClientConnector>(async () => client("gw-other"))
    const { registry } = registryWith(connectRemote)
    registry.syncSshHosts([lab])
    await registry.remoteClient("gw-lab").catch(() => undefined)
    await vi.waitFor(() =>
      expect(registry.list().find((each) => each.gatewayId === "gw-lab")?.status).toBe(
        "refused",
      ),
    )
    registry.dispose()
  })
})
