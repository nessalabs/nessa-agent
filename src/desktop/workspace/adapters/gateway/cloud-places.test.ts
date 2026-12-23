import { describe, expect, it, vi } from "vitest"
import type { GatewayRegistryPort } from "../../application/gateway-registry"
import type { GatewaySnapshot } from "../../model/gateway-id"
import { cloudPlaces, SIGN_IN_WAIT_MS } from "./cloud-places"

type Status = { state: string; signIn?: { state: string; url?: string } }

function setup(options: {
  statuses?: Status[]
  started?: Status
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
      calls: {
        machines: { getBoatStatus: boat.status, signInBoat: boat.signIn },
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
  it("reads Boat's sign-in as one of three answers", async () => {
    expect(await setup({ statuses: [{ state: "connected" }] }).places.boat()).toBe(
      "connected",
    )
    expect(await setup({ statuses: [{ state: "locked" }] }).places.boat()).toBe("locked")
    expect(await setup({ statuses: [{ state: "nope" }] }).places.boat()).toBe(
      "signed-out",
    )
  })

  it("opens Boat's page and waits for the sign-in to come back", async () => {
    const { places, opened } = setup({
      started: {
        state: "signed-out",
        signIn: { state: "waiting", url: "https://boat/x" },
      },
      statuses: [
        { state: "signed-out", signIn: { state: "waiting" } },
        { state: "connected" },
      ],
    })
    expect(await places.signIn()).toBe("connected")
    expect(opened).toEqual(["https://boat/x"])
  })

  it("gives up on a sign-in that stops waiting, or that never finishes", async () => {
    const stopped = setup({
      started: { state: "signed-out", signIn: { state: "waiting", url: "u" } },
      statuses: [{ state: "signed-out", signIn: { state: "failed" } }],
    })
    expect(await stopped.places.signIn()).toBe("failed")
    const forever = setup({
      started: { state: "signed-out", signIn: { state: "waiting", url: "u" } },
      statuses: Array.from({ length: SIGN_IN_WAIT_MS / 1000 + 5 }, () => ({
        state: "signed-out",
        signIn: { state: "waiting" },
      })),
    })
    expect(await forever.places.signIn()).toBe("failed")
  })

  it("finds the person's box through the registry, and says who the Mac is", async () => {
    const { places, registry } = setup({})
    expect(await places.box()).toEqual({ gatewayId: "gw-box", boxId: "box-1" })
    expect(registry.ensureCloudBox).toHaveBeenCalledWith("boat")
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
