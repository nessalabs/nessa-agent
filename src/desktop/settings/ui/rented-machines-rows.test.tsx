// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ComputeAccounts, ComputeGroups } from "@nessa/client"
import { ClockProvider } from "../../../clock"
import { VaultProvider, type VaultSource } from "../../../vault"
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
const vault = (status: VaultSource["status"]): VaultSource => ({
  status,
  setup: async () => "unlocked",
  unlock: async () => "unlocked",
  lock: async () => "locked",
  changePassphrase: async () => "locked",
})
const open = vault(async () => "unlocked")
const render = (gateway?: RentedMachinesGateway) =>
  act(async () =>
    root.render(
      <ClockProvider now={() => NOW} elapsed={() => 0}>
        <VaultProvider source={open}>
          <RentedMachinesProvider gateway={gateway}>
            <RentedMachinesRows />
          </RentedMachinesProvider>
        </VaultProvider>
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
const question = () => document.querySelector("[data-compute-question]")
const inputs = () => [...must(dialog()).querySelectorAll("input")]
const submit = () =>
  act(async () => {
    must(must(dialog()).querySelector("form")).dispatchEvent(
      new Event("submit", { bubbles: true, cancelable: true }),
    )
  })

const escape = () =>
  act(async () => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
const look = () => act(async () => void window.dispatchEvent(new Event("focus")))
const tick = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)))
const running = (...names: string[]): ComputeGroups => ({
  groups: names.map((group) => ({
    group,
    machines: 2,
    ready: true,
    endsAt: NOW / 1000 + 3600,
  })),
  complete: true,
})

it("[COMPUTE-021|test|each-state-has-its-words-and-one-button] never offers to connect what it could not read", async () => {
  const cases = [
    [undefined, "absent", "connect", ""],
    [
      fake({ accounts: () => new Promise<Told<ComputeAccounts>>(() => {}) }),
      "reading",
      "connect",
      "Loading…",
    ],
    [fake({ accounts: async () => no("vault_locked") }), "locked", "unlock", "Locked"],
    [
      fake({ accounts: async () => no("forbidden") }),
      "unread",
      "retry",
      "Only someone who manages",
    ],
    [fake(), "disconnected", "connect", "Not connected"],
    [
      fake({ accounts: async () => ok(accounts(true, true)) }),
      "connected",
      "disconnect",
      "Connected",
    ],
  ] as const
  for (const [gateway, state, action, words] of cases) {
    await render(gateway)
    for (const cloud of ["modal", "lambda"]) {
      expect(row(cloud).getAttribute("data-compute-state")).toBe(state)
      expect(row(cloud).textContent).toContain(words)
      const buttons = [...row(cloud).querySelectorAll("button")]
      expect(buttons.map((each) => each.getAttribute("data-compute-action"))).toEqual([
        action,
      ])
      expect(buttons[0].disabled).toBe(state === "absent" || state === "reading")
    }
  }
})

it("[COMPUTE-021|test|a-failed-read-is-never-not-connected] says so when the read after a connect fails", async () => {
  let told: Told<ComputeAccounts> = ok(accounts(false, false))
  const gateway = fake({ accounts: async () => told })
  await render(gateway)
  await press(row("lambda"), "connect")
  await type(inputs()[0], "secret")
  told = { ok: false, refused: {} }
  await submit()
  expect(dialog()).toBeNull()
  expect(row("lambda").getAttribute("data-compute-state")).toBe("unread")
  expect(row("lambda").textContent).toContain("Nessa didn’t answer.")
  told = ok(accounts(false, true))
  await press(row("lambda"), "retry")
  expect(row("lambda").getAttribute("data-compute-state")).toBe("connected")
  told = { ok: false, refused: {} }
  await look()
  expect(row("lambda").getAttribute("data-compute-state")).toBe("connected")
  expect(row("lambda").textContent).toContain("Nessa didn’t answer.")
})

it("[COMPUTE-021|test|unlock-reads-again] reads again when the vault was already unlocked elsewhere", async () => {
  let locked = true
  await render(
    fake({
      accounts: async () => (locked ? no("vault_locked") : ok(accounts(false, true))),
    }),
  )
  locked = false
  await press(row("lambda"), "unlock")
  expect(row("lambda").getAttribute("data-compute-state")).toBe("connected")
})

it("[COMPUTE-021|test|only-the-newest-read-is-shown] drops a read that an unlock or an action has overtaken", async () => {
  const answers: ((told: Told<ComputeAccounts>) => void)[] = []
  const gateway = fake({
    accounts: () =>
      new Promise<Told<ComputeAccounts>>((answer) => void answers.push(answer)),
  })
  const give = (at: number, told: Told<ComputeAccounts>) =>
    act(async () => {
      must(answers[at])(told)
      await new Promise((settled) => setTimeout(settled))
    })
  await render(gateway)
  const first = answers.length - 1
  await give(first, ok(accounts(false, false)))
  await press(row("modal"), "connect")
  const [id, key] = inputs()
  await type(id, "ak-1")
  await type(key, "as-1")
  await submit()
  expect(answers).toHaveLength(first + 2)
  await give(first + 1, ok(accounts(true, false)))
  expect(row("modal").getAttribute("data-compute-state")).toBe("connected")

  await act(async () => void window.dispatchEvent(new Event("focus")))
  await press(row("modal"), "disconnect")
  expect(answers).toHaveLength(first + 4)
  await give(first + 3, ok(accounts(false, false)))
  await give(first + 2, ok(accounts(true, false)))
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
  await escape()
  expect(dialog()).toBeNull()
  await press(row("modal"), "connect")
  expect(inputs().map((each) => each.value)).toEqual(["", ""])
  await escape()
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
  await escape()
  await press(row("lambda"), "connect")
  expect(document.querySelector("[data-compute-warning]")?.textContent).toContain(
    "costs money",
  )
  await render(fake({ accounts: async () => ok(accounts(true, true)) }))
  expect(row("lambda").textContent).toContain("cost money")
  expect(row("modal").textContent).not.toContain("cost money")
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
  expect(question()?.textContent).toContain("Everything on its 2 machines is lost")
  await press(must(question()), "keep")
  expect(gateway.stop).not.toHaveBeenCalled()
  await press(must(group()), "stop")
  await press(must(question()), "confirm")
  expect(gateway.stop).toHaveBeenCalledWith({ cloud: "lambda", group: "sweep" })
  expect(group()).toBeNull()
})

it("[COMPUTE-023|test|machines-at-boat-are-listed-and-stopped] shows Boat's machines and no second way to sign in", async () => {
  const boat = { cloud: "boat", connected: true, endsMachinesItself: true } as const
  const base = accounts(false, false)
  const gateway = fake({
    accounts: async () => ok({ ...base, accounts: [boat, ...base.accounts] }),
    groups: vi.fn(async () => ok(running("xp-1"))),
  })
  await render(gateway)
  expect(host.querySelector('[data-setting="boat"]')).toBeNull()
  const group = must(host.querySelector('[data-compute-group="xp-1"]'))
  expect(group.textContent).toContain("Boat · 2 machines")
  await press(group, "stop")
  await press(must(question()), "confirm")
  expect(gateway.stop).toHaveBeenCalledWith({ cloud: "boat", group: "xp-1" })
  await render(fake())
  expect(host.querySelector("[data-compute-group]")).toBeNull()
})

it("[COMPUTE-023|test|a-refused-key-is-given-up-only-when-told] says machines may still run before it lets go", async () => {
  let saved = true
  const gateway = fake({
    accounts: async () => ok(accounts(false, saved)),
    groups: async () => no("compute_key_refused"),
    disconnect: vi.fn(async (params: { leaveMachines?: boolean }) => {
      if (!params.leaveMachines) return no("compute_key_refused")
      saved = false
      return ok({})
    }),
  })
  await render(gateway)
  expect(row("lambda").textContent).toContain("Lambda refused this key.")
  await press(row("lambda"), "disconnect")
  expect(gateway.disconnect).toHaveBeenLastCalledWith({ cloud: "lambda" })
  expect(question()?.textContent).toContain("whether machines still run there")
  await press(must(question()), "keep")
  expect(gateway.disconnect).toHaveBeenCalledTimes(1)
  await press(row("lambda"), "disconnect")
  await press(must(question()), "confirm")
  expect(gateway.disconnect).toHaveBeenLastCalledWith({
    cloud: "lambda",
    leaveMachines: true,
  })
  expect(row("lambda").textContent).toBe("LambdaNot connectedConnect…")
})

it("[COMPUTE-022|test|closing-the-dialog-does-not-hide-the-outcome] says on the row how a connect ended", async () => {
  let answer: (told: Told<unknown>) => void = () => {}
  const gateway = fake({
    connect: vi.fn(() => new Promise<Told<unknown>>((settle) => void (answer = settle))),
  })
  await render(gateway)
  await press(row("lambda"), "connect")
  await type(inputs()[0], "secret")
  await submit()
  await escape()
  expect(row("lambda").textContent).toContain("Connecting…")
  expect(button(row("lambda"), "connect")?.disabled).toBe(true)
  await act(async () => answer(no("compute_key_refused")))
  expect(row("lambda").querySelector('[role="alert"]')?.textContent).toBe(
    "Lambda refused this key.",
  )
  await press(row("lambda"), "connect")
  expect(must(dialog()).querySelector('[role="alert"]')).toBeNull()
})

it("[COMPUTE-022|test|a-refusal-never-hides-the-overrun] keeps the warning, and drops the refusal once it is over", async () => {
  let groups = running("sweep")
  const gateway = fake({
    accounts: async () => ok(accounts(false, true)),
    groups: async () => ok(groups),
    disconnect: vi.fn(async () => no("compute_in_use")),
  })
  await render(gateway)
  await press(row("lambda"), "disconnect")
  expect(row("lambda").textContent).toContain("Machines still run at Lambda")
  expect(row("lambda").textContent).toContain("cost money")
  groups = running("sweep")
  await look()
  expect(row("lambda").textContent).not.toContain("Machines still run")
  expect(row("lambda").textContent).toContain("cost money")
})

it("[COMPUTE-023|test|running-groups-are-looked-at-again] looks every half minute, says that it looks, and lets a slow answer land", async () => {
  vi.useFakeTimers()
  let names = ["one"]
  const groups = vi.fn(
    () =>
      new Promise<Told<ComputeGroups>>((answer) => {
        const found = running(...names)
        setTimeout(() => answer(ok(found)), 45_000)
      }),
  )
  await render(fake({ accounts: async () => ok(accounts(false, true)), groups }))
  expect(row("lambda").querySelector('[role="status"]')?.textContent).toContain(
    "Looking for running machines",
  )
  await tick(31_000)
  await look()
  expect(groups).toHaveBeenCalledTimes(1)
  names = ["one", "two"]
  await tick(15_000)
  expect(row("lambda").querySelector('[role="status"]')).toBeNull()
  expect(host.querySelectorAll("[data-compute-group]")).toHaveLength(1)
  await tick(80_000)
  expect(host.querySelectorAll("[data-compute-group]")).toHaveLength(2)
})

it("[COMPUTE-023|test|a-stopped-group-is-shown-stopping] shows a group its provider still lists as stopping", async () => {
  const gateway = fake({
    accounts: async () => ok(accounts(false, true)),
    groups: async () => ok(running("sweep")),
  })
  await render(gateway)
  const group = () => must(host.querySelector('[data-compute-group="sweep"]'))
  const stop = must(button(group(), "stop"))
  stop.focus()
  await press(group(), "stop")
  const focused = document.activeElement
  expect(question()?.contains(focused)).toBe(true)
  expect(focused?.getAttribute("data-compute-action")).not.toBe("confirm")
  await press(must(question()), "confirm")
  expect(button(group(), "stop")?.textContent).toBe("Stopping…")
  expect(button(group(), "stop")?.disabled).toBe(true)
})

it("[COMPUTE-023|test|the-last-question-goes-when-the-key-works-again] asks to leave machines only while the key is refused", async () => {
  let works = false
  const gateway = fake({
    accounts: async () => ok(accounts(false, true)),
    groups: async () => (works ? ok(running("sweep")) : no("compute_key_refused")),
    disconnect: vi.fn(async () => no("compute_key_refused")),
  })
  await render(gateway)
  await press(row("lambda"), "disconnect")
  expect(question()).not.toBeNull()
  works = true
  await look()
  expect(question()).toBeNull()
  expect(row("lambda").querySelector('[role="alert"]')).toBeNull()
})

it("[COMPUTE-022|test|an-account-found-connected-closes-the-dialog] forgets the key when the account turns out connected", async () => {
  let saved = false
  const gateway = fake({
    accounts: async () => ok(accounts(false, saved)),
    connect: vi.fn(async () => {
      saved = true
      return { ok: false, refused: {} } as const
    }),
  })
  await render(gateway)
  await press(row("lambda"), "connect")
  await type(inputs()[0], "secret")
  await submit()
  expect(dialog()).toBeNull()
  expect(row("lambda").getAttribute("data-compute-state")).toBe("connected")
})
