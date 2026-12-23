// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ComputeAccounts, ComputeGroups } from "@nessa/client"
import { ClockProvider } from "../../../clock"
import type { RentedMachinesGateway, Told } from "../adapters/rented-machines-gateway"
import type { Refused } from "../model/rented-machines"
import { RentedMachinesRows } from "./rented-machines-rows"
import { RentedMachinesProvider } from "./settings-wiring"

const NOW = 1_000_000_000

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

const ok = <T,>(value: T): Told<T> => ({ ok: true, value })
const no = (refusal: Refused["refusal"]) => ({ ok: false, refused: { refusal } }) as const
const accounts = (modal: boolean, lambda: boolean): ComputeAccounts => ({
  accounts: [
    { cloud: "modal", connected: modal, endsMachinesItself: true },
    { cloud: "lambda", connected: lambda, endsMachinesItself: false },
  ],
  complete: true,
})
const none: ComputeGroups = { groups: [], complete: true }

function fake<T extends Partial<RentedMachinesGateway> = object>(over?: T) {
  return {
    accounts: vi.fn(async () => ok(accounts(false, false))),
    connect: vi.fn(async () => ok({})),
    disconnect: vi.fn(async () => ok({})),
    groups: vi.fn(async () => ok(none)),
    stop: vi.fn(async () => ok({})),
    ...(over as T),
  }
}
const render = (gateway?: RentedMachinesGateway) =>
  act(async () =>
    root.render(
      <ClockProvider now={() => NOW} elapsed={() => 0}>
        <RentedMachinesProvider gateway={gateway}>
          <RentedMachinesRows />
        </RentedMachinesProvider>
      </ClockProvider>,
    ),
  )
function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("not there")
  return value
}
const row = (cloud: string) => must(host.querySelector(`[data-setting="${cloud}"]`))
const button = (within: Element, action: string) =>
  within.querySelector<HTMLButtonElement>(`[data-compute-action="${action}"]`)
const press = (within: Element, action: string) =>
  act(async () => must(button(within, action)).click())
const type = (input: HTMLInputElement, value: string) =>
  act(async () => {
    must(Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set).call(
      input,
      value,
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
const dialog = () => document.querySelector("[data-compute-dialog]")
const inputs = () => [...must(dialog()).querySelectorAll("input")]
const submit = () =>
  act(async () => {
    must(must(dialog()).querySelector("form")).dispatchEvent(
      new Event("submit", { bubbles: true, cancelable: true }),
    )
  })

it("[COMPUTE-021|test|each-state-has-its-words-and-one-button] never offers to connect what it could not read", async () => {
  const cases = [
    [undefined, "absent", "connect"],
    [
      fake({ accounts: () => new Promise<Told<ComputeAccounts>>(() => {}) }),
      "reading",
      "connect",
    ],
    [fake({ accounts: async () => no("vault_locked") }), "locked", "unlock"],
    [fake({ accounts: async () => no("forbidden") }), "unread", "retry"],
    [fake(), "disconnected", "connect"],
    [fake({ accounts: async () => ok(accounts(true, true)) }), "connected", "disconnect"],
  ] as const
  for (const [gateway, state, action] of cases) {
    await render(gateway)
    for (const cloud of ["modal", "lambda"]) {
      expect(row(cloud).getAttribute("data-compute-state")).toBe(state)
      const buttons = [...row(cloud).querySelectorAll("button")]
      expect(buttons.map((each) => each.getAttribute("data-compute-action"))).toEqual([
        action,
      ])
      expect(buttons[0].disabled).toBe(state === "absent" || state === "reading")
    }
  }
})

it("[COMPUTE-021|test|only-the-newest-read-is-shown] drops a read that an unlock or an action has overtaken", async () => {
  const answers: ((told: Told<ComputeAccounts>) => void)[] = []
  const gateway = fake({
    accounts: () =>
      new Promise<Told<ComputeAccounts>>((answer) => void answers.push(answer)),
  })
  await render(gateway)
  await act(async () => answers[0](ok(accounts(false, false))))
  await press(row("modal"), "connect")
  const [id, key] = inputs()
  await type(id, "ak-1")
  await type(key, "as-1")
  await submit()
  expect(answers).toHaveLength(2)
  await act(async () => answers[1](ok(accounts(true, false))))
  expect(row("modal").getAttribute("data-compute-state")).toBe("connected")

  await act(async () => void window.dispatchEvent(new Event("focus")))
  await press(row("modal"), "disconnect")
  expect(answers).toHaveLength(4)
  await act(async () => answers[3](ok(accounts(false, false))))
  await act(async () => answers[2](ok(accounts(true, false))))
  expect(row("modal").getAttribute("data-compute-state")).toBe("disconnected")
})

it("[COMPUTE-022|test|a-key-is-asked-for-in-its-parts-and-forgotten] asks Modal for two parts and Lambda for one", async () => {
  const gateway = fake({ connect: vi.fn(async () => no("compute_key_refused")) })
  await render(gateway)
  await press(row("modal"), "connect")
  const fields = inputs()
  expect(
    [...must(dialog()).querySelectorAll("label")].map((each) => each.textContent),
  ).toEqual(["Token ID", "Token secret"])
  await type(fields[1], "as-secret")
  await submit()
  expect(gateway.connect).not.toHaveBeenCalled()
  await type(fields[0], " ak-1 ")
  await submit()
  expect(gateway.connect).toHaveBeenCalledWith({
    cloud: "modal",
    keyId: "ak-1",
    key: "as-secret",
  })
  expect(must(dialog()).querySelector('[role="alert"]')?.textContent).toBe(
    "Modal refused this key.",
  )
  await act(async () => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  expect(dialog()).toBeNull()
  await press(row("modal"), "connect")
  expect(inputs().map((each) => each.value)).toEqual(["", ""])
  await act(async () => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  gateway.connect.mockClear()
  await press(row("lambda"), "connect")
  await type(inputs()[0], "secret")
  await submit()
  expect(gateway.connect).toHaveBeenCalledWith({ cloud: "lambda", key: "secret" })
})

it("[COMPUTE-022|test|the-overrun-is-said-before-and-after-connecting] warns where Nessa has to end the machines", async () => {
  await render(fake())
  await press(row("modal"), "connect")
  expect(document.querySelector("[data-compute-warning]")).toBeNull()
  await act(async () => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  await press(row("lambda"), "connect")
  expect(document.querySelector("[data-compute-warning]")?.textContent).toContain(
    "costs money",
  )
  await render(fake({ accounts: async () => ok(accounts(true, true)) }))
  expect(row("lambda").textContent).toContain("costs money")
  expect(row("modal").textContent).not.toContain("costs money")
})

it("[COMPUTE-023|test|a-running-group-is-stopped-after-one-question] lists a group and stops it only when told", async () => {
  let groups: ComputeGroups = {
    groups: [{ group: "sweep", machines: 2, ready: true, endsAt: NOW / 1000 + 3600 }],
    complete: true,
  }
  const gateway = fake({
    accounts: async () => ok(accounts(false, true)),
    groups: async () => ok(groups),
    stop: vi.fn(async () => {
      groups = none
      return ok({ stopped: 2 })
    }),
  })
  await render(gateway)
  const group = () => host.querySelector('[data-compute-group="sweep"]')
  expect(group()?.textContent).toContain("2 machines · 1 h left")
  await press(must(group()), "stop")
  expect(group()?.textContent).toContain("Everything on them is lost")
  await press(must(group()), "keep-running")
  expect(gateway.stop).not.toHaveBeenCalled()
  await press(must(group()), "stop")
  await press(must(group()), "confirm-stop")
  expect(gateway.stop).toHaveBeenCalledWith({ cloud: "lambda", group: "sweep" })
  expect(group()).toBeNull()
})

it("[COMPUTE-023|test|a-refused-key-is-given-up-only-when-told] says machines may still run before it lets go", async () => {
  const gateway = fake({
    accounts: async () => ok(accounts(false, true)),
    groups: async () => no("compute_key_refused"),
    disconnect: vi.fn(async (params: { leaveMachines?: boolean }) =>
      params.leaveMachines ? ok({}) : no("compute_key_refused"),
    ),
  })
  await render(gateway)
  expect(row("lambda").textContent).toContain("Lambda refused this key.")
  await press(row("lambda"), "disconnect")
  expect(gateway.disconnect).toHaveBeenLastCalledWith({ cloud: "lambda" })
  expect(row("lambda").textContent).toContain("whether machines still run there")
  await press(row("lambda"), "keep")
  expect(gateway.disconnect).toHaveBeenCalledTimes(1)
  await press(row("lambda"), "disconnect")
  await press(row("lambda"), "leave")
  expect(gateway.disconnect).toHaveBeenLastCalledWith({
    cloud: "lambda",
    leaveMachines: true,
  })
})
