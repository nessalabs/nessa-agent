import { describe, expect, it, vi } from "vitest"
import type { GatewayRegistryPort } from "../../application/gateway-registry"
import type { GatewaySnapshot } from "../../model/gateway-id"
import { cloudPlaces, SIGN_IN_WAIT_MS } from "./cloud-places"

type Status = { state: string; signIn?: { state: string; url?: string } }

function setup(options: {
  statuses?: Status[]
  started?: Status
  agent37?: string
  gateways?: GatewaySnapshot[]
}) {
  const statuses = [...(options.statuses ?? [])]
  const boat = {
    status: vi.fn(async () => statuses.shift() ?? { state: "signed-out" }),
    signIn: vi.fn(async () => options.started ?? { state: "signed-out" }),
  }
  let gateways = options.gateways ?? []
  const listeners = new Set<(each: readonly GatewaySnapshot[]) => void>()
  const registry = {
    list: () => gateways,
    subscribe: (listener: (each: readonly GatewaySnapshot[]) => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    wake: vi.fn(async () => {}),
    ensureCloudBox: vi.fn(async () => ({
      gatewayId: "gw-box",
      cloudBox: { boxId: "box-1", cloud: "boat" },
    })),
  } as unknown as GatewayRegistryPort
  const clock = { now: 0 }
  const timers: { at: number; run: () => void }[] = []
  const opened: string[] = []
  const places = cloudPlaces({
    connected: async () => ({
      machines: {
        getBoatStatus: boat.status,
        signInBoat: boat.signIn,
        getAgent37Status: async () => ({ state: options.agent37 }),
        getBoxProvider: async () => ({ cloud: "agent37" }),
      } as never,
      productSession: { gatewayId: "mac-id" },
    }),
    registry,
    open: (url) => opened.push(url),
    after: (ms, run) => {
      const timer = { at: clock.now + ms, run }
      timers.push(timer)
      // A poll's wait is answered on the next tick; a deadline never comes.
      if (ms <= 1000)
        queueMicrotask(() => {
          clock.now = Math.max(clock.now, timer.at)
          if (timers.includes(timer)) run()
        })
      return () => timers.splice(timers.indexOf(timer), 1)
    },
    now: () => clock.now,
    pollMs: 1000,
  })
  const publish = (next: GatewaySnapshot[]) => {
    gateways = next
    listeners.forEach((listener) => listener(next))
  }
  return { places, boat, registry, opened, publish }
}

const box = (status: string) =>
  ({ gatewayId: "gw-box", status }) as unknown as GatewaySnapshot

describe("the cloud half of switching where a project runs", () => {
  it("asks for no sign-in when Boat is connected or its key is locked", async () => {
    for (const state of ["connected", "locked"]) {
      const { places, boat } = setup({ statuses: [{ state }] })
      expect(await places.connect("boat", () => true)).toBe(state)
      expect(boat.signIn).not.toHaveBeenCalled()
    }
  })

  it("[PROJPLACE-002|test|no-sign-in-for-an-old-pick] opens no sign-in page once nobody wants it", async () => {
    const early = setup({ statuses: [{ state: "signed-out" }] })
    await early.places.connect("boat", () => false)
    expect(early.boat.signIn).not.toHaveBeenCalled()
    const late = setup({
      statuses: [{ state: "signed-out" }],
      started: {
        state: "signed-out",
        signIn: { state: "waiting", url: "https://boat.example/authorize" },
      },
    })
    let asked = 0
    await late.places.connect("boat", () => asked++ === 0)
    expect(late.boat.signIn).toHaveBeenCalledTimes(1)
    expect(late.opened).toEqual([])
  })

  it("[PROJPLACE-002|test|a-cloud-with-no-sign-in-says-so] says that a cloud with a key isn't connected, and opens nothing", async () => {
    for (const [state, answer] of [
      ["connected", "connected"],
      ["locked", "locked"],
      ["disconnected", "not-connected"],
    ] as const) {
      const { places, boat, opened } = setup({ agent37: state })
      expect(await places.connect("agent37", () => true)).toBe(answer)
      expect(boat.signIn).not.toHaveBeenCalled()
      expect(opened).toEqual([])
    }
  })

  it("opens Boat's page and waits for the sign-in to come back", async () => {
    const { places, opened } = setup({
      started: {
        state: "signed-out",
        signIn: { state: "waiting", url: "https://boat/x" },
      },
      statuses: [
        { state: "signed-out" },
        { state: "signed-out", signIn: { state: "waiting" } },
        { state: "connected" },
      ],
    })
    expect(await places.connect("boat", () => true)).toBe("connected")
    expect(opened).toEqual(["https://boat/x"])
  })

  it("gives up on a sign-in that stops waiting, or that never finishes", async () => {
    const stopped = setup({
      started: { state: "signed-out", signIn: { state: "waiting", url: "u" } },
      statuses: [
        { state: "signed-out" },
        { state: "signed-out", signIn: { state: "failed" } },
      ],
    })
    expect(await stopped.places.connect("boat", () => true)).toBe("failed")
    const forever = setup({
      started: { state: "signed-out", signIn: { state: "waiting", url: "u" } },
      statuses: Array.from({ length: SIGN_IN_WAIT_MS / 1000 + 5 }, () => ({
        state: "signed-out",
        signIn: { state: "waiting" },
      })),
    })
    expect(await forever.places.connect("boat", () => true)).toBe("failed")
  })

  it("finds the person's box through the registry, and says who the Mac is", async () => {
    const { places, registry } = setup({})
    expect(await places.chosen()).toBe("agent37")
    expect(await places.box("agent37")).toEqual({ gatewayId: "gw-box", boxId: "box-1" })
    expect(registry.ensureCloudBox).toHaveBeenCalledWith("agent37")
    expect(await places.identity()).toBe("mac-id")
  })

  it("wakes a box and waits until it answers, or says why it will not", async () => {
    const asleep = setup({ gateways: [box("disconnected")] })
    const reached = asleep.places.reach("gw-box")
    await vi.waitFor(() => expect(asleep.registry.wake).toHaveBeenCalledWith("gw-box"))
    asleep.publish([box("connected")])
    await expect(reached).resolves.toBeUndefined()

    const refused = setup({ gateways: [box("disconnected")] })
    const said = refused.places.reach("gw-box")
    await vi.waitFor(() => expect(refused.registry.wake).toHaveBeenCalled())
    refused.publish([box("auth-refused")])
    await expect(said).rejects.toThrow("auth-refused")

    const awake = setup({ gateways: [box("connected")] })
    await expect(awake.places.reach("gw-box")).resolves.toBeUndefined()
    expect(awake.registry.wake).not.toHaveBeenCalled()
  })
})
