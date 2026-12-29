// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import { CloudProvider, type CloudDevice, type CloudSources } from "../../cloud"
import { inMemoryCloudDevices } from "../../cloud/adapters/in-memory/in-memory-cloud-devices"
import { standInWorld, testNow } from "../../cloud/testing/stand-in-world"
import { createToasts, Toaster, ToastsProvider } from "../../toasts"
import { signInsSeen } from "../adapters/sign-ins-seen"
import { cloudDevicesSurface } from "./cloud-devices-surface"
import { NewSignInNotice } from "./new-sign-in-notice"

const device = (deviceId: string, name: string, signedInAt: number): CloudDevice => ({
  deviceId,
  name,
  kind: "computer",
  here: deviceId === "here",
  signedInAt,
})
const seed = [
  device("late", "Old laptop", testNow - 1),
  device("here", "This Mac", testNow - 5),
  device("mini", "Mac mini", testNow - 9),
]

let host: HTMLElement
let root: Root
let world: ReturnType<typeof standInWorld>
beforeEach(async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  )
  localStorage.clear()
  world = standInWorld()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  await cloudDevicesSurface.preload()
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
})

async function shown(devices: readonly CloudDevice[] = seed) {
  const toasts = createToasts({ now: () => 0, after: () => () => {} })
  const sources: CloudSources = { devices: inMemoryCloudDevices(devices, world.ports) }
  let ids = 0
  await act(async () =>
    root.render(
      <ToastsProvider toasts={toasts}>
        <CloudProvider sources={{}} newId={() => `press-${++ids}`}>
          <ClockProvider now={() => testNow} elapsed={() => 0}>
            <NewSignInNotice sources={sources} />
          </ClockProvider>
        </CloudProvider>
        <Toaster />
      </ToastsProvider>,
    ),
  )
  await act(async () => {})
  return sources.devices
}
const said = () => document.body.textContent ?? ""
const button = (name: string) =>
  [...document.querySelectorAll("button")].find(
    (each) => (each.getAttribute("aria-label") ?? each.textContent) === name,
  )
const press = async (name: string) => {
  const found = button(name)
  if (!found) throw new Error(`No button ${name}`)
  await act(async () => found.click())
  await act(async () => {})
}

it("[NDEV-083|test|notice-signs-out] tells of a new sign-in, and signs it out from there", async () => {
  const devices = await shown()
  expect(said()).toContain("Old laptop signed in to your account")
  expect(host.querySelector("[data-toast] [data-mark=device]")).not.toBeNull()
  await press("See devices")
  expect(said()).toContain("This Mac")
  await press("Sign Old laptop out")
  expect(said()).toContain("It leaves your account at once.")
  await press("Sign out")
  expect((await devices?.devices())?.map((each) => each.deviceId)).toEqual([
    "here",
    "mini",
  ])
  expect(said()).toContain("Mac mini")
  expect(said()).not.toContain("Old laptop")
})

it("[NDEV-083|test|notice-closed] a closed notice stays closed, also in the next window", async () => {
  await shown()
  await press("Close")
  expect(said()).not.toContain("signed in to your account")
  expect(signInsSeen.current()).toMatchObject({ signedInAt: testNow - 1 })
  await act(async () => root.render(null))
  await shown()
  expect(said()).not.toContain("signed in to your account")
})

it("[NDEV-083|test|nothing-new] says nothing of devices that were there before", async () => {
  await shown(seed.slice(1))
  expect(said()).toBe("")
})
