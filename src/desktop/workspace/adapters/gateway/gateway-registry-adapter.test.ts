import { describe, expect, it, vi } from "vitest"
import {
  CallFailed,
  NessaConnectionClosedError,
  NessaGatewayIdentityError,
  NessaRpcError,
  type WindowClient,
} from "@nessa/client/internal"
import { REFUSED_BY_CLOUD_DETAIL } from "../../model/gateway-entry"
import type { CloudBox } from "../../model/cloud-box"
import { refusing } from "@nessa/client/testing"
import { LOCAL_GATEWAY_ID, type PersistedRemoteGateway } from "../../model/gateway-id"
import {
  inMemoryGatewayCredentialStore,
  type RemoteGatewayStore,
} from "../storage/gateway-store"
import {
  CLOUD_BOX_ENSURE_ATTEMPTS,
  CLOUD_BOX_AUTO_WAKES,
  CLOUD_BOX_ANSWER_TIMEOUT_MS,
  CLOUD_BOX_FIND_INTERVAL_MS,
  CLOUD_BOX_LOOKUP_TIMEOUT_MS,
  createGatewayRegistry,
  type CloudBoxRecordedState,
  type RemoteClient,
  type RemoteClientConnector,
} from "./gateway-registry-adapter"

const noOtherBoxes = {
  tryAgain: async (): Promise<never> => {
    throw new Error("nobody asked for a box again")
  },
  list: async () => ({ items: [], otherMachines: [], unread: [] }),
  takeOffTheList: async () => {},
}

function memoryStore(initial: readonly PersistedRemoteGateway[] = []): {
  store: RemoteGatewayStore
  current: () => readonly PersistedRemoteGateway[]
} {
  let saved = [...initial]
  return {
    store: {
      read: () => saved,
      write: (next) => {
        saved = [...next]
      },
    },
    current: () => saved,
  }
}

function fakeRemoteClient(gatewayId: string): {
  client: RemoteClient
  closed: ReturnType<typeof vi.fn>
  emitState: (
    state:
      | { status: "connected" }
      | { status: "reconnecting" }
      | { status: "closed"; error: Error },
  ) => void
} {
  const closed = vi.fn()
  const stateListeners = new Set<
    (
      state:
        | { status: "connected" }
        | { status: "reconnecting" }
        | { status: "closed"; error: Error },
    ) => void
  >()
  const client = {
    productSession: { gatewayId },
    connectionState: { status: "connected" },
    onConnectionStateChange: (listener: (state: never) => void) => {
      stateListeners.add(listener as never)
      return () => stateListeners.delete(listener as never)
    },
    on: () => () => {},
    onClose: () => () => {},
    close: closed,

    window: {
      openPreview: async (target: { sessionId: string; port: number }) => ({
        ticket: `preview:${target.sessionId}:${target.port}`,
      }),
    },
  } as unknown as RemoteClient
  return {
    client,
    closed,
    emitState: (state) => {
      for (const l of stateListeners) l(state)
    },
  }
}

describe("createGatewayRegistry (ADR 1417 G3, G4, G7, G8, G9, G11)", () => {
  const localStub = {
    label: "This Mac",
    url: "local",
    workspace: {} as never,
    terminals: {} as never,
    channels: {} as never,
  }

  it("verifies handshake before persisting, keeps credentials out of metadata store, and deduplicates by stable gatewayId (G7, B4, M6)", async () => {
    const { store, current } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const first = fakeRemoteClient("gw-cloud-1")
    const second = fakeRemoteClient("gw-cloud-1")
    let call = 0
    const connectRemote: RemoteClientConnector = vi.fn(async () => {
      call += 1
      return call === 1 ? first.client : second.client
    })

    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 1000,
      after: () => () => {},
      connectRemote,
    })

    const added = await registry.add({
      label: "Cloud Box",
      url: "wss://box1.example.com",
      credential: "tok-1",
    })
    expect(added.gatewayId).toBe("gw-cloud-1")
    expect(added.status).toBe("connected")
    expect(current()).toHaveLength(1)
    expect("credential" in current()[0]).toBe(false)
    expect(credentialStore.read("gw-cloud-1")).toBe("tok-1")

    // Re-pairing updates URL, label, and credential in place without duplicating.
    const repaired = await registry.add({
      label: "Cloud Box v2",
      url: "wss://box1-rotated.example.com",
      credential: "tok-2",
    })
    expect(repaired.gatewayId).toBe("gw-cloud-1")
    expect(repaired.label).toBe("Cloud Box v2")
    expect(first.closed).toHaveBeenCalledTimes(1)
    expect(current()).toHaveLength(1)
    expect(credentialStore.read("gw-cloud-1")).toBe("tok-2")
    registry.dispose()
  })

  it("refuses cleartext remote ws://, missing/local gatewayId, and auth failures without persisting (G7, G9, M5, M6)", async () => {
    const { store, current } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const connectRemote: RemoteClientConnector = vi.fn(async ({ url }) => {
      if (url.includes("revoked")) {
        throw new NessaRpcError("not_signed_in", "token revoked")
      }
      if (url.includes("local-spoof")) {
        return fakeRemoteClient(LOCAL_GATEWAY_ID).client
      }
      return fakeRemoteClient("").client
    })

    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 1000,
      after: () => () => {},
      connectRemote,
    })

    await expect(
      registry.add({ label: "Bad", url: "ws://remote.example.com", credential: "tok" }),
    ).rejects.toMatchObject({ reason: "invalid-url" })

    await expect(
      registry.add({
        label: "Revoked",
        url: "wss://revoked.example.com",
        credential: "bad-tok",
      }),
    ).rejects.toMatchObject({ reason: "auth-refused" })

    await expect(
      registry.add({
        label: "Spoof",
        url: "wss://local-spoof.example.com",
        credential: "tok",
      }),
    ).rejects.toMatchObject({ reason: "connect-failed" })

    await expect(
      registry.add({ label: "NoId", url: "wss://noid.example.com", credential: "tok" }),
    ).rejects.toMatchObject({ reason: "connect-failed" })

    expect(current()).toHaveLength(0)
    expect(registry.list()).toHaveLength(1)
    registry.dispose()
  })

  it("transitions to auth-refused on live credential_expired close and refuses silent reconnect (G9, M2, M3)", async () => {
    const { store } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const remote = fakeRemoteClient("gw-live")
    const connectRemote: RemoteClientConnector = vi.fn(async () => remote.client)

    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 1000,
      after: () => () => {},
      connectRemote,
    })

    await registry.add({
      label: "Live Box",
      url: "wss://live.example.com",
      credential: "tok",
    })
    expect(connectRemote).toHaveBeenCalledTimes(1)

    remote.emitState({
      status: "closed",
      error: new NessaConnectionClosedError(4003, ""),
    })
    expect(registry.list().find((g) => g.gatewayId === "gw-live")?.status).toBe(
      "auth-refused",
    )

    // reconnect() and wake() must both refuse when auth-refused (G9, R2-M2).
    registry.reconnect("gw-live")
    expect(connectRemote).toHaveBeenCalledTimes(1)
    await expect(registry.wake!("gw-live")).rejects.toMatchObject({
      reason: "auth-refused",
    })
    registry.dispose()
  })

  it.each([
    { refreshToken: "r1", status: "connected", connects: 2 },
    { refreshToken: undefined, status: "auth-refused", connects: 1 },
  ])(
    "after an expired hosted session closes, ends $status with refresh token $refreshToken",
    async ({ refreshToken, status, connects }) => {
      const { store } = memoryStore()
      const remotes = [fakeRemoteClient("org-acme"), fakeRemoteClient("org-acme")]
      let next = 0
      const connectRemote: RemoteClientConnector = vi.fn(
        async () => remotes[next++]!.client,
      )
      const clock = { now: 1000 }
      const timers = new Set<() => void>()
      const registry = createGatewayRegistry({
        local: localStub,
        store,
        credentialStore: inMemoryGatewayCredentialStore(),
        now: () => clock.now,
        after: (_ms, run) => {
          timers.add(run)
          return () => timers.delete(run)
        },
        connectRemote,
      })
      await registry.add({
        label: "Acme Corp",
        url: "wss://acme.example.com",
        credential: `nessa-hosted:${JSON.stringify({ token: "id", expiresAt: 60, refreshToken })}`,
      })
      const stop = registry.entry("org-acme")!.workspace.subscribe(() => {})
      await new Promise((resolve) => setTimeout(resolve, 0))
      expect(registry.list()[1]?.status).toBe("connected")

      remotes[0]!.emitState({
        status: "closed",
        error: new NessaConnectionClosedError(4003, ""),
      })
      clock.now = 60_000
      for (const run of [...timers]) run()
      await new Promise((resolve) => setTimeout(resolve, 0))

      expect(registry.list()[1]?.status).toBe(status)
      expect(connectRemote).toHaveBeenCalledTimes(connects)
      stop()
      registry.dispose()
    },
  )

  it("restores persisted remote without credential as auth-refused with zero reconnects (R2-M1)", () => {
    const { store } = memoryStore([
      {
        gatewayId: "gw-restored",
        label: "Restored Box",
        url: "wss://restored.example.com/",
        addedAtMs: 500,
      },
    ])
    const connectRemote = vi.fn()
    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore: inMemoryGatewayCredentialStore(),
      now: () => 1000,
      after: () => () => {},
      connectRemote,
    })

    const restored = registry.list().find((g) => g.gatewayId === "gw-restored")
    expect(restored?.status).toBe("auth-refused")
    expect(connectRemote).not.toHaveBeenCalled()
    registry.dispose()
  })

  it("persists isOrganization for hosted gateways and keeps them in organizations() as auth-refused after restart", async () => {
    const { store, current } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const orgClient = fakeRemoteClient("org-acme")
    const connectRemote: RemoteClientConnector = vi.fn(async () => orgClient.client)
    const hosted = `nessa-hosted:${JSON.stringify({
      token: "id-token-1",
      expiresAt: 9_999_999,
    })}`

    const firstRegistry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 1000,
      after: () => () => {},
      connectRemote,
    })

    const added = await firstRegistry.add({
      label: "Acme Corp",
      url: "wss://acme.example.com",
      credential: hosted,
    })
    expect(added.isOrganization).toBe(true)
    expect(current()[0]?.isOrganization).toBe(true)
    expect("credential" in current()[0]).toBe(false)
    expect(firstRegistry.organizations().map((g) => g.gatewayId)).toEqual(["org-acme"])
    firstRegistry.dispose()

    const restarted = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore: inMemoryGatewayCredentialStore(),
      now: () => 2000,
      after: () => () => {},
      connectRemote: vi.fn(),
    })

    const orgs = restarted.organizations()
    expect(orgs).toHaveLength(1)
    expect(orgs[0]).toMatchObject({
      gatewayId: "org-acme",
      label: "Acme Corp",
      isOrganization: true,
      status: "auth-refused",
    })
    restarted.dispose()
  })

  it("updates URL and reconnects on updateEndpoint (G8) and removes cleanly on remove() (G11)", async () => {
    const { store, current } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const first = fakeRemoteClient("gw-devbox")
    const second = fakeRemoteClient("gw-devbox")
    let calls = 0
    const connectRemote: RemoteClientConnector = vi.fn(async () => {
      calls += 1
      return calls === 1 ? first.client : second.client
    })
    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 1000,
      after: () => () => {},
      connectRemote,
    })

    await registry.add({
      label: "Devbox",
      url: "wss://devbox-1.example.com",
      credential: "tok",
    })
    registry.updateEndpoint!("gw-devbox", "wss://devbox-2.example.com")
    expect(current()[0].url).toBe("wss://devbox-2.example.com/")
    expect(first.closed).toHaveBeenCalledTimes(1)

    await expect(registry.remove(LOCAL_GATEWAY_ID)).rejects.toMatchObject({
      reason: "cannot-remove-local",
    })

    await registry.remove("gw-devbox")
    expect(current()).toHaveLength(0)
    expect(credentialStore.read("gw-devbox")).toBeNull()
    expect(registry.list()).toHaveLength(1)
    registry.dispose()
  })

  it("rejects and closes a reconnected endpoint reporting a different gatewayId", async () => {
    const { store } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const original = fakeRemoteClient("gw-original")
    const imposter = fakeRemoteClient("gw-other-server")
    let calls = 0
    const connectRemote: RemoteClientConnector = vi.fn(async () => {
      calls += 1
      return calls === 1 ? original.client : imposter.client
    })
    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 1000,
      after: () => () => {},
      connectRemote,
    })

    await registry.add({
      label: "Box",
      url: "wss://box-1.example.com",
      credential: "tok",
    })
    registry.updateEndpoint!("gw-original", "wss://box-reassigned.example.com")
    // Allow reconnect promise to settle.
    await Promise.resolve()
    await Promise.resolve()
    expect(imposter.closed).toHaveBeenCalledTimes(1)
    expect(registry.list().find((g) => g.gatewayId === "gw-original")?.status).toBe(
      "refused",
    )
    registry.dispose()
  })

  it("pins remote recovery and withholds the attachment API after an identity refusal", async () => {
    const remote = fakeRemoteClient("gw-original")
    const connect = vi.fn(async () => remote.client as unknown as WindowClient)
    const registry = createGatewayRegistry({
      local: localStub,
      store: memoryStore().store,
      now: () => 1000,
      after: () => () => {},
      connect,
    })
    await registry.add({
      label: "Box",
      url: "wss://box.example.com",
      credential: "tok",
    })
    expect(connect).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ pinGatewayIdentity: true }),
    )
    const before = registry.entry("gw-original")
    const topology = vi.fn()
    registry.onTopologyChange(topology)

    remote.emitState({ status: "closed", error: new NessaGatewayIdentityError() })

    expect(topology).toHaveBeenCalledTimes(1)
    expect(registry.entry("gw-original")).toMatchObject({
      status: "refused",
      gatewayId: "gw-original",
      terminals: before?.terminals,
    })
    await expect(registry.remoteFiles("gw-original")).rejects.toMatchObject({
      reason: "offline",
    })
    registry.dispose()
  })

  it("asks a gateway for a preview ticket of its own chat, and none once it is removed", async () => {
    const remote = fakeRemoteClient("gw-preview")
    const registry = createGatewayRegistry({
      local: localStub,
      store: memoryStore().store,
      credentialStore: inMemoryGatewayCredentialStore(),
      now: () => 1000,
      after: () => () => {},
      connectRemote: async () => remote.client,
    })
    await registry.add({
      label: "Preview box",
      url: "wss://preview.example.com",
      credential: "tok",
    })
    await expect(registry.openPreview?.("gw-preview", "chat", 3000)).resolves.toEqual({
      endpoint: "wss://preview.example.com/",
      ticket: "preview:chat:3000",
    })
    await registry.remove("gw-preview")
    await expect(
      registry.openPreview?.("gw-preview", "chat", 3000),
    ).rejects.toMatchObject({ reason: "offline" })
    registry.dispose()
  })

  it("coalesces concurrent wake() calls (G3) and marks refused on wake error (G4)", async () => {
    const { store } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const remote = fakeRemoteClient("gw-sleepy")
    let resolveWake!: () => void
    let rejectWake!: (err: Error) => void
    let mode: "ok" | "fail" = "ok"
    const wakeGateway = vi.fn(
      () =>
        new Promise<void>((resolve, reject) => {
          if (mode === "ok") resolveWake = resolve
          else rejectWake = reject
        }),
    )

    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 1000,
      after: () => () => {},
      connectRemote: async () => remote.client,
      wakeGateway,
    })

    await registry.add({
      label: "Sleepy Box",
      url: "wss://sleepy.example.com",
      credential: "tok",
    })

    const p1 = registry.wake!("gw-sleepy")
    const p2 = registry.wake!("gw-sleepy")
    expect(wakeGateway).toHaveBeenCalledTimes(1)
    expect(registry.list().find((g) => g.gatewayId === "gw-sleepy")?.status).toBe(
      "waking",
    )
    resolveWake()
    await Promise.all([p1, p2])

    // G4: wake refusal marks gateway refused with detail.
    mode = "fail"
    const p3 = registry.wake!("gw-sleepy")
    rejectWake(new Error("quota exceeded"))
    await expect(p3).rejects.toThrow("quota exceeded")
    const after = registry.list().find((g) => g.gatewayId === "gw-sleepy")
    expect(after?.status).toBe("refused")
    expect(after?.detail).toBe("quota exceeded")
    registry.dispose()
  })

  it("finds or makes, sleeps, wakes with URL rotation (G8), and deletes a Cloud Box gateway (#1420)", async () => {
    const { store, current } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const remote1 = fakeRemoteClient("gw-cloud-1")
    const remote2 = fakeRemoteClient("gw-cloud-1")
    let calls = 0
    const connectRemote: RemoteClientConnector = vi.fn(async () => {
      calls += 1
      return calls === 1 ? remote1.client : remote2.client
    })
    const cloudBoxes = {
      ...noOtherBoxes,
      ensure: vi.fn(async (cloud: "boat" | "agent37") => ({
        boxId: "11111111-2222-3333-4444-555555555555",
        name: "Cloud Box",
        cloud,
        url: "wss://box-1.example.com",
        credential: "enroll-secret",
      })),
      wake: vi.fn(async () => ({
        url: "wss://box-1-rotated.example.com",
      })),
      // Still being made: a failure asks again later and changes nothing here.
      state: vi.fn(async () => "provisioning" as const),
      sleep: vi.fn(async () => {}),
      delete: vi.fn(async () => {}),
    }

    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 2000,
      after: () => () => {},
      connectRemote,
      cloudBoxes,
      newId: () => "11111111-2222-3333-4444-555555555555",
    })

    // Two projects switching at once share one enrollment, so the second
    // never replaces the connection the first was given.
    const [created, together] = await Promise.all([
      registry.ensureCloudBox!("agent37"),
      registry.ensureCloudBox!("agent37"),
    ])
    expect(together).toBe(created)
    // The gateway's id is the one its own handshake reported.
    expect(created.gatewayId).toBe("gw-cloud-1")
    expect(cloudBoxes.ensure).toHaveBeenCalledWith("agent37")
    // Held now, asking again is the same box, with nothing asked of the cloud.
    expect((await registry.ensureCloudBox!("agent37")).gatewayId).toBe("gw-cloud-1")
    expect(cloudBoxes.ensure).toHaveBeenCalledTimes(1)
    expect(created.cloudBox).toEqual({
      boxId: "11111111-2222-3333-4444-555555555555",
      cloud: "agent37",
    })
    expect(credentialStore.read("gw-cloud-1")).toBe("enroll-secret")
    expect(current()[0]?.cloudBox?.boxId).toBe("11111111-2222-3333-4444-555555555555")

    await registry.sleepCloudBox!("gw-cloud-1")
    expect(cloudBoxes.sleep).toHaveBeenCalledWith("11111111-2222-3333-4444-555555555555")
    expect(registry.list().find((g) => g.gatewayId === "gw-cloud-1")?.status).toBe(
      "disconnected",
    )

    // G8: wake refreshes rotated URL and reconnects.
    await registry.wake!("gw-cloud-1")
    expect(cloudBoxes.wake).toHaveBeenCalledWith("11111111-2222-3333-4444-555555555555")
    expect(current()[0]?.url).toBe("wss://box-1-rotated.example.com/")

    // G11: deleteCloudBox destroys VM and removes gateway.
    await registry.deleteCloudBox!("gw-cloud-1")
    expect(cloudBoxes.delete).toHaveBeenCalledWith("11111111-2222-3333-4444-555555555555")
    expect(registry.list().map((g) => g.gatewayId)).toEqual(["local"])
    expect(credentialStore.read("gw-cloud-1")).toBeNull()
    registry.dispose()
  })

  describe("finding a Cloud Box that stopped answering (#1427)", () => {
    function movingBox(
      after: (ms: number, run: () => void) => () => void = () => () => {},
    ) {
      const { store, current } = memoryStore()
      const clients = Array.from({ length: 12 }, () => fakeRemoteClient("gw-moved"))
      const dialed: string[] = []
      let answered = 0
      const connectRemote: RemoteClientConnector = vi.fn(async ({ url }) => {
        dialed.push(url)
        await box.opening
        if (!box.answers) throw new Error("gateway did not answer")
        const next = clients[answered++]
        if (!next) throw new Error("no more clients")
        return next.client
      })
      const box = {
        state: "running" as CloudBoxRecordedState | undefined,
        answers: true,
        opening: Promise.resolve() as Promise<void>,
        releaseSleep: () => {},
      }
      const cloudBoxes = {
        ...noOtherBoxes,
        ensure: vi.fn(async (cloud: "boat" | "agent37") => ({
          boxId: "22222222-3333-4444-5555-666666666666",
          name: "Moving box",
          cloud,
          url: "wss://box-quick-1.example.com",
          credential: "enroll-secret",
        })),
        wake: vi.fn(async () => ({ url: "wss://box-quick-2.example.com" })),
        state: vi.fn(async () => box.state),
        sleep: vi.fn(
          () =>
            new Promise<void>((resolve) => {
              box.releaseSleep = resolve
            }),
        ),
        delete: vi.fn(async () => {}),
      }
      const clock = { now: 10_000 }
      const registry = createGatewayRegistry({
        local: localStub,
        store,
        credentialStore: inMemoryGatewayCredentialStore(),
        now: () => clock.now,
        after,
        connectRemote,
        cloudBoxes,
        newId: () => "22222222-3333-4444-5555-666666666666",
      })
      const row = () => registry.list().find((g) => g.gatewayId === "gw-moved")
      const drop = (index: number) =>
        clients[index]!.emitState({ status: "closed", error: new Error("socket closed") })
      return { registry, cloudBoxes, clients, dialed, current, box, clock, row, drop }
    }

    it("wakes a running box and follows it to its new address with nothing pressed", async () => {
      const { registry, cloudBoxes, dialed, current, drop } = movingBox()
      await registry.ensureCloudBox!("boat")
      drop(0)
      await vi.waitFor(() => expect(dialed.at(-1)).toBe("wss://box-quick-2.example.com/"))
      expect(cloudBoxes.state).toHaveBeenCalledWith(
        "22222222-3333-4444-5555-666666666666",
      )
      expect(cloudBoxes.wake).toHaveBeenCalledTimes(1)
      expect(current()[0]?.url).toBe("wss://box-quick-2.example.com/")
      registry.dispose()
    })

    it("says why a box stays awake, and never a call's own name", async () => {
      const { registry, cloudBoxes, row } = movingBox()
      await registry.ensureCloudBox!("boat")
      cloudBoxes.sleep.mockRejectedValueOnce(refusing("box_active_work"))
      const saidOnRow = { name: "GatewayRegistryError", reason: "said-on-row" }
      await expect(registry.sleepCloudBox!("gw-moved")).rejects.toMatchObject(saidOnRow)
      expect(row()?.detail).toMatch(/^Still at work/)
      cloudBoxes.sleep.mockRejectedValueOnce(refusing("vault_locked"))
      await expect(registry.sleepCloudBox!("gw-moved")).rejects.toMatchObject(saidOnRow)
      expect(row()?.detail).toMatch(/^Your saved sign-ins are locked/)
      cloudBoxes.sleep.mockRejectedValueOnce(
        new CallFailed("boxes.sleep", "timed_out", "unknown"),
      )
      await expect(registry.sleepCloudBox!("gw-moved")).rejects.toMatchObject(saidOnRow)
      expect(row()?.detail).toBe("Could not sleep")
      registry.dispose()
    })

    it("asks at most once per interval, however often the socket fails", async () => {
      const { registry, cloudBoxes, dialed, clock, drop } = movingBox()
      await registry.ensureCloudBox!("boat")
      drop(0)
      await vi.waitFor(() => expect(dialed).toHaveLength(2))
      drop(1)
      drop(1)
      clock.now += CLOUD_BOX_FIND_INTERVAL_MS - 1
      drop(1)
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(cloudBoxes.state).toHaveBeenCalledTimes(1)
      registry.dispose()
    })

    it("leaves a box asleep and stops retrying it, and stops looking for one that is gone", async () => {
      const asleep = movingBox()
      await asleep.registry.ensureCloudBox!("boat")
      asleep.box.state = "sleeping"
      asleep.drop(0)
      await vi.waitFor(() => expect(asleep.row()?.detail).toBe("Sleeping"))
      expect(asleep.row()?.status).toBe("disconnected")
      // Parked: the old socket's later failures no longer reach the row.
      asleep.clock.now += CLOUD_BOX_FIND_INTERVAL_MS + 1
      asleep.drop(0)
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(asleep.row()?.detail).toBe("Sleeping")
      expect(asleep.cloudBoxes.state).toHaveBeenCalledTimes(1)
      expect(asleep.cloudBoxes.wake).not.toHaveBeenCalled()
      asleep.registry.dispose()

      const gone = movingBox()
      await gone.registry.ensureCloudBox!("boat")
      gone.box.state = "deleted"
      gone.drop(0)
      await vi.waitFor(() =>
        expect(gone.row()?.detail).toBe("This Cloud Box no longer exists."),
      )
      expect(gone.cloudBoxes.wake).not.toHaveBeenCalled()
      gone.registry.dispose()
    })

    it("asks nothing while the socket reconnects by itself", async () => {
      const { registry, cloudBoxes, clients } = movingBox()
      await registry.ensureCloudBox!("boat")
      clients[0]!.emitState({ status: "reconnecting" })
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(cloudBoxes.state).not.toHaveBeenCalled()
      registry.dispose()
    })

    it("does not wake a box whose sleep finished while the cloud was asked", async () => {
      const { registry, cloudBoxes, box, drop } = movingBox()
      await registry.ensureCloudBox!("boat")
      let answer!: (state: CloudBoxRecordedState) => void
      cloudBoxes.state.mockImplementationOnce(
        () =>
          new Promise<CloudBoxRecordedState>((resolve) => {
            answer = resolve
          }),
      )
      drop(0)
      await vi.waitFor(() => expect(cloudBoxes.state).toHaveBeenCalledTimes(1))
      const sleeping = registry.sleepCloudBox!("gw-moved")
      box.releaseSleep()
      await sleeping
      answer("running")
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(cloudBoxes.wake).not.toHaveBeenCalled()
      registry.dispose()
    })

    it("leaves a box woken by hand alone when an older answer says it sleeps", async () => {
      const { registry, cloudBoxes, box, dialed, row, drop } = movingBox()
      await registry.ensureCloudBox!("boat")
      let answer!: (state: CloudBoxRecordedState) => void
      cloudBoxes.state.mockImplementationOnce(
        () =>
          new Promise<CloudBoxRecordedState>((resolve) => {
            answer = resolve
          }),
      )
      drop(0)
      await vi.waitFor(() => expect(cloudBoxes.state).toHaveBeenCalledTimes(1))
      // Pressed by a person while the cloud is still being asked. The woken
      // gateway takes a moment to answer at its new address.
      let opened!: () => void
      box.opening = new Promise<void>((resolve) => {
        opened = resolve
      })
      await registry.wake!("gw-moved")
      await vi.waitFor(() => expect(dialed).toHaveLength(2))
      // The older answer arrives while the woken entry is still connecting.
      answer("sleeping")
      await new Promise((resolve) => setTimeout(resolve, 20))
      // It is still the woken box connecting, not a parked one.
      expect(row()?.detail).not.toBe("Sleeping")
      expect(row()?.status).not.toBe("disconnected")
      opened()
      await vi.waitFor(() => expect(row()?.status).toBe("connected"))
      expect(row()?.detail).toBeUndefined()
      expect(cloudBoxes.wake).toHaveBeenCalledTimes(1)
      registry.dispose()
    })

    it("keeps a refused sign-in refused when an older answer arrives", async () => {
      const { registry, cloudBoxes, clients, row, drop } = movingBox()
      await registry.ensureCloudBox!("boat")
      let answer!: (state: CloudBoxRecordedState) => void
      cloudBoxes.state.mockImplementationOnce(
        () =>
          new Promise<CloudBoxRecordedState>((resolve) => {
            answer = resolve
          }),
      )
      drop(0)
      await vi.waitFor(() => expect(cloudBoxes.state).toHaveBeenCalledTimes(1))
      // The credential is then refused on the same entry.
      clients[0]!.emitState({
        status: "closed",
        error: new NessaConnectionClosedError(4003, ""),
      })
      await vi.waitFor(() => expect(row()?.status).toBe("auth-refused"))
      answer("sleeping")
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(row()?.status).toBe("auth-refused")
      expect(cloudBoxes.wake).not.toHaveBeenCalled()
      registry.dispose()
    })

    it("holds the entry while a sleep is carried out: no Reconnect, pairing again or removal (#1531)", async () => {
      const { registry, cloudBoxes, box, dialed, row } = movingBox()
      await registry.ensureCloudBox!("boat")
      const sleeping = registry.sleepCloudBox!("gw-moved")
      await vi.waitFor(() => expect(cloudBoxes.sleep).toHaveBeenCalledTimes(1))

      registry.reconnect("gw-moved")
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(dialed).toHaveLength(1)
      await expect(registry.remove("gw-moved")).rejects.toMatchObject({
        reason: "offline",
      })
      await expect(registry.wake!("gw-moved")).rejects.toMatchObject({
        reason: "offline",
      })
      await expect(
        registry.add({
          label: "Again",
          url: "wss://box-quick-1.example.com",
          credential: "tok",
        }),
      ).rejects.toMatchObject({ reason: "offline" })
      expect(row()).toBeDefined()
      expect(cloudBoxes.wake).not.toHaveBeenCalled()

      // Once the cloud answers, the row is asleep and nothing it refused ran.
      // Only the attempt to pair again dialed, and the entry kept its mount.
      box.releaseSleep()
      await sleeping
      expect(row()?.detail).toBe("Sleeping")
      expect(dialed).toHaveLength(2)
      await registry.remove("gw-moved")
      expect(row()).toBeUndefined()
      registry.dispose()
    })

    it("keeps credentials refused during a sleep refused, whatever the cloud answers (#1531)", async () => {
      const { registry, cloudBoxes, clients, dialed, row } = movingBox()
      await registry.ensureCloudBox!("boat")
      let fail!: () => void
      cloudBoxes.sleep.mockImplementationOnce(
        () =>
          new Promise<void>((_, reject) => {
            fail = () => reject(new Error("This Cloud Box is still at work"))
          }),
      )
      const sleeping = registry.sleepCloudBox!("gw-moved")
      await vi.waitFor(() => expect(cloudBoxes.sleep).toHaveBeenCalledTimes(1))
      clients[0]!.emitState({
        status: "closed",
        error: new NessaConnectionClosedError(4003, ""),
      })
      fail()
      await expect(sleeping).rejects.toThrow("still at work")
      expect(row()?.status).toBe("auth-refused")
      expect(dialed).toHaveLength(1)
      expect(clients[0]!.closed).toHaveBeenCalled()
      registry.dispose()
    })

    it("keeps a live connection when the cloud refuses Sleep (#1531)", async () => {
      const { registry, cloudBoxes, dialed, row } = movingBox()
      await registry.ensureCloudBox!("boat")
      cloudBoxes.sleep.mockImplementationOnce(() =>
        Promise.reject(new Error("This Cloud Box is still at work")),
      )
      await expect(registry.sleepCloudBox!("gw-moved")).rejects.toThrow("still at work")
      expect(row()?.status).toBe("connected")
      expect(row()?.detail).toBe("This Cloud Box is still at work")
      // The connection that never dropped is kept, not dialed again.
      expect(dialed).toHaveLength(1)
      registry.dispose()
    })

    it("gives up on a cloud that never answers, and drops its late answer (#1531)", async () => {
      const timers: { ms: number; run: () => void; stopped: boolean }[] = []
      const after = (ms: number, run: () => void) => {
        const timer = { ms, run, stopped: false }
        timers.push(timer)
        return () => {
          timer.stopped = true
        }
      }
      const fire = (ms: number) => {
        for (const timer of timers.filter((t) => t.ms === ms && !t.stopped)) {
          timer.stopped = true
          timer.run()
        }
      }
      const { registry, cloudBoxes, box, row } = movingBox(after)
      await registry.ensureCloudBox!("boat")
      const sleeping = registry.sleepCloudBox!("gw-moved")
      await vi.waitFor(() => expect(cloudBoxes.sleep).toHaveBeenCalledTimes(1))
      fire(CLOUD_BOX_ANSWER_TIMEOUT_MS)
      await expect(sleeping).rejects.toMatchObject({ reason: "offline" })
      expect(row()?.status).toBe("connected")
      // The entry is offered again, and the sleep's late answer changes nothing.
      box.releaseSleep()
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(row()?.detail).not.toBe("Sleeping")
      expect(row()?.status).toBe("connected")
      await registry.remove("gw-moved")
      expect(row()).toBeUndefined()
      registry.dispose()
    })

    it("asks again after a lookup that never answers (#1531)", async () => {
      const timers: { ms: number; run: () => void }[] = []
      const after = (ms: number, run: () => void) => {
        timers.push({ ms, run })
        return () => {
          timers.splice(timers.findIndex((t) => t.run === run) >>> 0, 1)
        }
      }
      const { registry, cloudBoxes, clock, drop } = movingBox(after)
      await registry.ensureCloudBox!("boat")
      cloudBoxes.state.mockImplementationOnce(() => new Promise(() => {}))
      drop(0)
      await vi.waitFor(() => expect(cloudBoxes.state).toHaveBeenCalledTimes(1))
      for (const timer of timers.filter((t) => t.ms === CLOUD_BOX_LOOKUP_TIMEOUT_MS)) {
        timer.run()
      }
      clock.now += CLOUD_BOX_FIND_INTERVAL_MS
      drop(0)
      await vi.waitFor(() => expect(cloudBoxes.state).toHaveBeenCalledTimes(2))
      await vi.waitFor(() => expect(cloudBoxes.wake).toHaveBeenCalledTimes(1))
      registry.dispose()
    })

    it("asks again on the mount's next failure after the box was still being made (#1531)", async () => {
      const { registry, cloudBoxes, box, clock, drop } = movingBox()
      await registry.ensureCloudBox!("boat")
      box.state = "provisioning"
      drop(0)
      await vi.waitFor(() => expect(cloudBoxes.state).toHaveBeenCalledTimes(1))
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(cloudBoxes.wake).not.toHaveBeenCalled()
      box.state = "running"
      clock.now += CLOUD_BOX_FIND_INTERVAL_MS
      drop(0)
      await vi.waitFor(() => expect(cloudBoxes.state).toHaveBeenCalledTimes(2))
      await vi.waitFor(() => expect(cloudBoxes.wake).toHaveBeenCalledTimes(1))
      registry.dispose()
    })

    it(`wakes a box at most ${CLOUD_BOX_AUTO_WAKES} times by itself, then asks for Wake`, async () => {
      const { registry, cloudBoxes, box, clock, row, drop } = movingBox()
      await registry.ensureCloudBox!("boat")
      // The box runs, but its gateway never answers at the woken address.
      box.answers = false
      drop(0)
      for (let wake = 1; wake <= CLOUD_BOX_AUTO_WAKES; wake += 1) {
        await vi.waitFor(() => expect(cloudBoxes.wake).toHaveBeenCalledTimes(wake))
        clock.now += CLOUD_BOX_FIND_INTERVAL_MS + 1
        registry.reconnect("gw-moved")
      }
      await vi.waitFor(() =>
        expect(row()?.detail).toBe(
          "This Cloud Box woke but its gateway did not answer. Press Wake to try again.",
        ),
      )
      expect(cloudBoxes.wake).toHaveBeenCalledTimes(CLOUD_BOX_AUTO_WAKES)

      // Pressed by a person, it is woken again, and answers.
      box.answers = true
      await registry.wake!("gw-moved")
      expect(cloudBoxes.wake).toHaveBeenCalledTimes(CLOUD_BOX_AUTO_WAKES + 1)
      await vi.waitFor(() => expect(row()?.status).toBe("connected"))
      registry.dispose()
    })
  })

  it("asks again for the same box after a lost answer or a failed enrollment, refuses a bad wake URL and sleep-while-waking, and cleans up a mid-dispose delete", async () => {
    const { store, current } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const genuine = fakeRemoteClient("gw-box-2")
    let connectCount = 0
    const connectRemote: RemoteClientConnector = vi.fn(async () => {
      connectCount += 1
      if (connectCount === 1) throw new Error("socket refused")
      return genuine.client
    })
    let resolveWake!: (res: { url: string }) => void
    let resolveDelete!: () => void
    let createCount = 0
    const cloudBoxes = {
      ...noOtherBoxes,
      ensure: vi.fn(async () => {
        createCount += 1
        // The first answer is lost (a timeout carries no refusal).
        if (createCount === 1) throw new Error("request timed out")
        return {
          boxId: "22222222-3333-4444-5555-666666666666",
          name: "Box 2",
          cloud: "agent37" as const,
          url: "wss://box-2.example.com",
          credential: `tok-${createCount}`,
        }
      }),
      wake: vi.fn(
        () =>
          new Promise<{ url: string }>((resolve) => {
            resolveWake = resolve
          }),
      ),
      // Still being made: a failure asks again later and changes nothing here.
      state: vi.fn(async () => "provisioning" as const),
      sleep: vi.fn(async () => {}),
      delete: vi.fn(
        () =>
          new Promise<void>((resolve) => {
            resolveDelete = resolve
          }),
      ),
    }

    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 3000,
      after: () => () => {},
      connectRemote,
      cloudBoxes,
      newId: () => "22222222-3333-4444-5555-666666666666",
    })

    // A lost answer, then an enrollment that cannot connect, then success:
    // the gateway keeps one box per person, so nothing is made twice or deleted.
    const created = await registry.ensureCloudBox!("agent37")
    expect(created.gatewayId).toBe("gw-box-2")
    expect(cloudBoxes.ensure).toHaveBeenCalledTimes(3)
    expect(cloudBoxes.delete).not.toHaveBeenCalled()
    expect(credentialStore.read("gw-box-2")).toBe("tok-3")

    // sleepCloudBox refuses while wake is in flight, and an invalid wake URL rejects.
    const wakePromise = registry.wake!("gw-box-2")
    await expect(registry.sleepCloudBox!("gw-box-2")).rejects.toMatchObject({
      reason: "offline",
    })
    resolveWake({ url: "ws://insecure.example.com" })
    await expect(wakePromise).rejects.toMatchObject({ reason: "invalid-url" })

    // dispose() mid-delete still cleans credentialStore and persisted store.
    const deletePromise = registry.deleteCloudBox!("gw-box-2")
    registry.dispose()
    resolveDelete()
    await deletePromise
    expect(credentialStore.read("gw-box-2")).toBeNull()
    expect(current()).toEqual([])
  })

  it("does not ask again after a refusal a retry cannot change", async () => {
    const { store, current } = memoryStore()
    const cloudBoxes = {
      ...noOtherBoxes,
      ensure: vi.fn(async () => {
        throw refusing("box_admission_refused")
      }),
      wake: vi.fn(async () => ({ url: "wss://unused.example.com" })),
      // Still being made: a failure asks again later and changes nothing here.
      state: vi.fn(async () => "provisioning" as const),
      sleep: vi.fn(async () => {}),
      delete: vi.fn(async () => {}),
    }
    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore: inMemoryGatewayCredentialStore(),
      now: () => 3500,
      after: () => () => {},
      connectRemote: async () => {
        throw new Error("never reached")
      },
      cloudBoxes,
    })

    await expect(registry.ensureCloudBox!("agent37")).rejects.toMatchObject({
      refusal: "box_admission_refused",
    })
    expect(cloudBoxes.ensure).toHaveBeenCalledTimes(1)
    expect(cloudBoxes.delete).not.toHaveBeenCalled()
    expect(current()).toEqual([])
    registry.dispose()
  })

  it("asks again for the same box while its machine is still being set up", async () => {
    const { store } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const genuine = fakeRemoteClient("gw-box-4")
    let createCount = 0
    const cloudBoxes = {
      ...noOtherBoxes,
      ensure: vi.fn(async () => {
        createCount += 1
        if (createCount === 1) {
          throw refusing("box_still_being_set_up")
        }
        return {
          boxId: "44444444-3333-4444-5555-666666666666",
          name: "Retry Box",
          cloud: "agent37" as const,
          url: "wss://box-4.example.com",
          credential: "tok-4",
        }
      }),
      wake: vi.fn(async () => ({ url: "wss://unused.example.com" })),
      // Still being made: a failure asks again later and changes nothing here.
      state: vi.fn(async () => "provisioning" as const),
      sleep: vi.fn(async () => {}),
      delete: vi.fn(async () => {}),
    }
    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 3700,
      after: () => () => {},
      connectRemote: async () => genuine.client,
      cloudBoxes,
      newId: () => "44444444-3333-4444-5555-666666666666",
    })

    const created = await registry.ensureCloudBox!("agent37")
    expect(created.gatewayId).toBe("gw-box-4")
    expect(cloudBoxes.ensure).toHaveBeenCalledTimes(2)
    expect(cloudBoxes.delete).not.toHaveBeenCalled()
    registry.dispose()
  })

  it("gives up on a box it cannot enroll after every attempt, and deletes nothing", async () => {
    const { store, current } = memoryStore()
    const credentialStore = inMemoryGatewayCredentialStore()
    const cloudBoxes = {
      ...noOtherBoxes,
      ensure: vi.fn(async () => ({
        boxId: "33333333-4444-5555-6666-777777777777",
        name: "Unreachable Box",
        cloud: "agent37" as const,
        url: "wss://box-3.example.com",
        credential: "tok-3",
      })),
      wake: vi.fn(async () => ({ url: "wss://box-3.example.com" })),
      // Still being made: a failure asks again later and changes nothing here.
      state: vi.fn(async () => "provisioning" as const),
      sleep: vi.fn(async () => {}),
      delete: vi.fn(async () => {
        throw new Error("provider unavailable")
      }),
    }
    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore,
      now: () => 4000,
      after: () => () => {},
      connectRemote: async () => {
        throw new Error("socket refused")
      },
      cloudBoxes,
      newId: () => "33333333-4444-5555-6666-777777777777",
    })

    await expect(registry.ensureCloudBox!("agent37")).rejects.toThrow("socket refused")
    expect(cloudBoxes.ensure).toHaveBeenCalledTimes(CLOUD_BOX_ENSURE_ATTEMPTS)
    // The box is the person's, and other projects may run on it: never deleted here.
    expect(cloudBoxes.delete).not.toHaveBeenCalled()
    expect(current()).toEqual([])
    registry.dispose()
  })

  const boxId = "55555555-4444-5555-6666-777777777777"
  const goneBox: CloudBox = {
    boxId,
    name: "Studio",
    cloud: "boat",
    state: "refused",
    refusedFor: "gone",
    mayRun: false,
    extraMachines: [],
    lostItsLabel: false,
    onAnotherAccount: false,
  }

  function boxGotNewMachine() {
    const { store, current } = memoryStore()
    const found = (gateway: string) => ({
      boxId,
      name: "Studio",
      cloud: "boat" as const,
      url: `wss://${gateway}.example.com`,
      credential: `tok-${gateway}`,
    })
    const cloudBoxes = {
      ...noOtherBoxes,
      ensure: vi.fn(async () => found("first")),
      tryAgain: vi.fn(async () => found("second")),
      wake: vi.fn(async () => ({ url: "wss://unused.example.com" })),
      state: vi.fn(async () => "refused" as const),
      sleep: vi.fn(async () => {}),
      delete: vi.fn(async () => {}),
    }
    const clients: Record<string, ReturnType<typeof fakeRemoteClient>> = {}
    const registry = createGatewayRegistry({
      local: localStub,
      store,
      credentialStore: inMemoryGatewayCredentialStore(),
      now: () => 100_000,
      after: () => () => {},
      connectRemote: async ({ url }) => {
        const name = new URL(url).hostname.split(".")[0]
        const client = clients[name]
        if (client) throw new Error("the machine is gone")
        clients[name] = fakeRemoteClient(`gw-${name}`)
        return clients[name].client
      },
      cloudBoxes,
    })
    return { registry, cloudBoxes, clients, current }
  }

  it("keeps one entry for a box that got a new machine", async () => {
    const { registry, cloudBoxes, clients, current } = boxGotNewMachine()
    await registry.ensureCloudBox!("boat")
    clients.first.emitState({ status: "closed", error: new Error("gone") })
    await vi.waitFor(() =>
      expect(registry.list().find((each) => each.cloudBox)?.detail).toBe(
        REFUSED_BY_CLOUD_DETAIL,
      ),
    )

    await registry.cloudBoxes!.tryAgain(goneBox)

    expect(cloudBoxes.tryAgain).toHaveBeenCalledWith(goneBox)
    expect(current().map((record) => record.gatewayId)).toEqual(["gw-second"])
    registry.dispose()
  })

  it("asks for nothing when the box is connected already", async () => {
    const { registry, cloudBoxes } = boxGotNewMachine()
    await registry.ensureCloudBox!("boat")

    await registry.cloudBoxes!.tryAgain({ ...goneBox, state: "running" })

    expect(cloudBoxes.tryAgain).not.toHaveBeenCalled()
    registry.dispose()
  })

  it("asks one after the other when a box is tried again while it is being found", async () => {
    const { registry, cloudBoxes } = boxGotNewMachine()

    await Promise.all([
      registry.ensureCloudBox!("boat"),
      registry.cloudBoxes!.tryAgain(goneBox),
    ])

    expect(cloudBoxes.ensure).toHaveBeenCalledTimes(1)
    expect(cloudBoxes.tryAgain).not.toHaveBeenCalled()
    registry.dispose()
  })
})
