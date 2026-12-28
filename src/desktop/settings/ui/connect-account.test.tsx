// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { BoatStatus, ComputeAccounts } from "@nessa/client/internal"
import { VaultProvider } from "../../../vault"
import { vaultAt } from "../../../vault/testing/standing"
import { VaultDialog } from "../../../vault/ui/dialog"
import type { BoatGateway } from "../adapters/boat-gateway"
import type { RentedMachinesGateway, Told } from "../adapters/rented-machines-gateway"
import ConnectAccount from "./connect-account"
import { BoatProvider, RentedMachinesProvider } from "./settings-wiring"

let root: Root
let host: HTMLDivElement
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
})

const PAGE = "https://boat.dev/sign-in"
const out: BoatStatus = { state: "disconnected", signInAvailable: true }
const waiting: BoatStatus = { ...out, signIn: { state: "waiting", url: PAGE } }
const signedIn: BoatStatus = {
  state: "connected",
  environment: "nessa",
  image: "fixture-image",
  via: "signIn",
  login: "octo",
  signInAvailable: true,
}

function boat(first: BoatStatus) {
  let status = first
  const to = (next: BoatStatus) => {
    status = next
  }
  const gateway = {
    read: vi.fn(async () => status),
    signIn: vi.fn(async () => {
      to(waiting)
      return waiting
    }),
    cancelSignIn: vi.fn(async () => {
      to(out)
      return out
    }),
    disconnect: vi.fn(async () => out),
    open: vi.fn(),
    pollMs: 2_000,
  } satisfies BoatGateway
  return { gateway, to }
}

const ok = <T,>(value: T): Told<T> => ({ ok: true, value })
const accounts = (lambda: boolean): Told<ComputeAccounts> =>
  ok({
    items: [{ cloud: "lambda", connected: lambda, endsMachinesItself: false }],
    complete: true,
  })
const machines = (over: Partial<RentedMachinesGateway> = {}) =>
  ({
    accounts: vi.fn(async () => accounts(false)),
    connect: vi.fn(async () => ok({})),
    disconnect: vi.fn(async () => ok({})),
    groups: vi.fn(async () => ok({ items: [], complete: true })),
    stop: vi.fn(async () => ok({})),
    ...over,
  }) satisfies RentedMachinesGateway

async function ask(
  service: "boat" | "lambda",
  given: { boat?: BoatGateway; machines?: RentedMachinesGateway },
) {
  const onDone = vi.fn<(connected: boolean) => void>(() => root.render(null))
  await act(async () =>
    root.render(
      <VaultProvider source={vaultAt("unlocked")} dialog={VaultDialog}>
        <BoatProvider gateway={given.boat}>
          <RentedMachinesProvider gateway={given.machines}>
            <ConnectAccount service={service} onDone={onDone} />
          </RentedMachinesProvider>
        </BoatProvider>
      </VaultProvider>,
    ),
  )
  return onDone
}

const dialog = () => document.querySelector('[role="dialog"]')
const press = (name: string) =>
  act(async () => {
    const found = [...document.querySelectorAll("button")].find(
      (each) => each.textContent === name,
    )
    if (!found) throw new Error(`no ${name}`)
    found.click()
  })
const escape = () =>
  act(async () => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
const fill = (value: string) =>
  act(async () => {
    const input = dialog()?.querySelector("input")
    if (!input) throw new Error("no field")
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      value,
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })

it("[APPPICK-007|test|connected-already] answers without a dialog", async () => {
  const forBoat = await ask("boat", { boat: boat(signedIn).gateway })
  expect(dialog()).toBeNull()
  expect(forBoat.mock.calls).toEqual([[true]])
  await act(async () => root.render(null))
  const forLambda = await ask("lambda", {
    machines: machines({ accounts: async () => accounts(true) }),
  })
  expect(dialog()).toBeNull()
  expect(forLambda.mock.calls).toEqual([[true]])
})

it("[APPPICK-007|test|connects-here] signs in to Boat and answers once the browser is done", async () => {
  vi.useFakeTimers()
  const { gateway, to } = boat(out)
  const onDone = await ask("boat", { boat: gateway })
  expect(dialog()?.textContent).toContain("Sign in to Boat")
  await press("Sign in with Boat")
  expect(gateway.open).toHaveBeenCalledWith(PAGE)
  expect(dialog()?.textContent).toContain("Finish in your browser")
  expect(onDone).not.toHaveBeenCalled()
  to(signedIn)
  await act(async () => void (await vi.advanceTimersByTimeAsync(2_000)))
  expect(onDone.mock.calls).toEqual([[true]])
})

it("[APPPICK-007|test|connects-here] takes a key, says why it was refused, and then connects", async () => {
  let connected = false
  const connect = vi.fn(async ({ key }: { key: string }) => {
    if (key === "wrong")
      return { ok: false, refused: { refusal: "compute_key_refused" } } as const
    connected = true
    return ok({})
  })
  const onDone = await ask("lambda", {
    machines: machines({ connect, accounts: async () => accounts(connected) }),
  })
  await fill("wrong")
  await press("Connect Lambda")
  expect(dialog()?.textContent).toContain("Lambda refused this key.")
  expect(onDone).not.toHaveBeenCalled()
  await fill("right")
  await press("Connect Lambda")
  expect(connect).toHaveBeenLastCalledWith({ cloud: "lambda", key: "right" })
  expect(onDone.mock.calls).toEqual([[true]])
})

it("[APPPICK-007|test|closed-is-null] says it is not connected, and gives up a sign-in under way", async () => {
  const forLambda = await ask("lambda", { machines: machines() })
  await escape()
  expect(forLambda.mock.calls).toEqual([[false]])
  await act(async () => root.render(null))
  const { gateway } = boat(waiting)
  const forBoat = await ask("boat", { boat: gateway })
  await escape()
  expect(gateway.cancelSignIn).toHaveBeenCalledOnce()
  expect(forBoat.mock.calls).toEqual([[false]])
})

it("[APPPICK-007|test|closed-is-null] gives up a sign-in that starts after the dialog closed", async () => {
  const { gateway, to } = boat(out)
  let started: (status: BoatStatus) => void = () => undefined
  gateway.signIn.mockImplementation(() => new Promise((resolve) => (started = resolve)))
  const onDone = await ask("boat", { boat: gateway })
  await press("Sign in with Boat")
  await escape()
  expect(onDone.mock.calls).toEqual([[false]])
  to(waiting)
  await act(async () => started(waiting))
  expect(gateway.open).not.toHaveBeenCalled()
  expect(gateway.cancelSignIn).toHaveBeenCalledOnce()
})

it("[APPPICK-007|test|closed-is-null] leaves a sign-in that another window started since", async () => {
  const { gateway, to } = boat(out)
  let started: (status: BoatStatus) => void = () => undefined
  gateway.signIn.mockImplementation(() => new Promise((resolve) => (started = resolve)))
  await ask("boat", { boat: gateway })
  await press("Sign in with Boat")
  await escape()
  to({ ...out, signIn: { state: "waiting", url: `${PAGE}?another` } })
  await act(async () => started(waiting))
  expect(gateway.cancelSignIn).not.toHaveBeenCalled()
})

it("[APPPICK-007|test|closed-is-null] tells what became of a key that was on its way", async () => {
  let answered: (told: Told<object>) => void = () => undefined
  const connect = () => new Promise<Told<object>>((resolve) => (answered = resolve))
  const onDone = await ask("lambda", { machines: machines({ connect }) })
  await fill("right")
  await press("Connect Lambda")
  await escape()
  expect(dialog()).toBeNull()
  expect(onDone).not.toHaveBeenCalled()
  await act(async () => answered(ok({})))
  expect(onDone.mock.calls).toEqual([[true]])
})

it("[APPPICK-007|test|cannot-be-read] never leaves the page waiting on Boat with nothing shown", async () => {
  const { gateway } = boat({ state: "locked" })
  gateway.read
    .mockResolvedValueOnce({ state: "locked" })
    .mockRejectedValue(new Error("away"))
  await ask("boat", { boat: gateway })
  expect(dialog()?.textContent).toContain("Boat status could not be read.")
  gateway.read.mockImplementation(async () => ({ state: "locked" }))
  await press("Try again")
  expect(dialog()?.textContent).toContain("Unlock Nessa first.")
  gateway.read.mockResolvedValue(out)
  await press("Try again")
  expect(dialog()?.textContent).toContain("Sign in with Boat")
  expect(dialog()?.textContent).not.toContain("could not be read")
})

it("[APPPICK-007|test|locked-first] unlocks and then looks again", async () => {
  const read = vi
    .fn<RentedMachinesGateway["accounts"]>()
    .mockResolvedValueOnce({ ok: false, refused: { refusal: "vault_locked" } })
    .mockResolvedValue(accounts(false))
  const onDone = await ask("lambda", { machines: machines({ accounts: read }) })
  expect(read.mock.calls.length).toBeGreaterThan(1)
  expect(dialog()?.textContent).toContain("Connect Lambda")
  expect(onDone).not.toHaveBeenCalled()
})

it("[APPPICK-007|test|cannot-be-read] says why and asks again", async () => {
  const read = vi
    .fn<RentedMachinesGateway["accounts"]>()
    .mockResolvedValue({ ok: false, refused: { refusal: "not_allowed" } })
  await ask("lambda", { machines: machines({ accounts: read }) })
  expect(dialog()?.textContent).toContain("Only someone who manages this gateway")
  expect(dialog()?.querySelector("input")).toBeNull()
  read.mockResolvedValue(accounts(false))
  await press("Try again")
  expect(dialog()?.querySelector("input")).not.toBeNull()
})
