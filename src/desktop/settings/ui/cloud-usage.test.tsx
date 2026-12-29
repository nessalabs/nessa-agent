// @vitest-environment jsdom
import { act } from "react"
import { Provider } from "react-redux"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { NessaCloudStatus } from "@nessa/client/internal"
import {
  CloudProvider,
  CloudRefused,
  type AccountKeySource,
  type CloudRefusal,
  type CloudSources,
  type CloudUsage,
  type CopiesChange,
  type CopiesStanding,
} from "../../cloud"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import { EnvironmentScope } from "./environment-context"
import { EnvironmentsProvider, type SettingsEnvironments } from "./environments-provider"
import { NessaCloudRow } from "./nessa-cloud-row"
import { testStore } from "../../workspace/testing"
import type { PublishSource } from "../../publish/application/ports"
import { LeaveSettings, NessaCloudProvider } from "./settings-wiring"
import { desktopEventBus } from "../../adapters/desktop-event-bus"

const vault = vi.hoisted(() => ({
  opens: true,
  asks: undefined as (() => Promise<boolean>) | undefined,
}))
vi.mock("../../../vault", () => ({
  useVaultUnlock: () => async () => (vault.asks ? vault.asks() : vault.opens),
  useVaultSettled: () => 0,
}))

let host: HTMLElement
let root: Root
let ids = 0
beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vault.opens = true
  vault.asks = undefined
  ids = 0
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
})

const usage: CloudUsage = {
  tier: "free",
  publishing: "on",
  publishedPages: { used: 7, most: 10 },
  liveSeconds: { used: 43_200, most: 72_000 },
  storedBytes: { used: 146_800_640, most: 262_144_000 },
  readAt: 0,
}
const standing = (state: CopiesStanding["state"]): CopiesStanding => ({
  state,
  waiting: 0,
  copied: 0,
  onlyHere: 0,
  failed: 0,
  computers: [],
})

function asks<T>() {
  const asked: {
    answer: (value: T) => Promise<void>
    refuse: (r: CloudRefusal) => Promise<void>
  }[] = []
  return {
    asked,
    ask: () =>
      new Promise<T>((resolve, reject) => {
        asked.push({
          answer: (value) => act(async () => resolve(value)),
          refuse: (refusal) => act(async () => reject(new CloudRefused(refusal))),
        })
      }),
  }
}

function cloud() {
  const reads = asks<CloudUsage>()
  const standings = asks<CopiesStanding>()
  const answers = asks<void>()
  const presses: { id: string; change: CopiesChange }[] = []
  let tell = () => {}
  let tellCopies = () => {}
  const sources: CloudSources = {
    accountKey: {
      devices: async () => [],
      followDevices: () => () => {},
      standing: async () => ({ kind: "open", servers: "only_me", requests: [] }),
      follow: () => () => {},
      change: async () => {},
    },
    usage: {
      usage: reads.ask,
      follow: (changed) => {
        tell = changed
        return () => {}
      },
    },
    copies: {
      standing: standings.ask,
      statesOf: async () => new Map(),
      rows: async () => ({ rows: [] }),
      open: async () => {
        throw new CloudRefused({ kind: "gone" })
      },
      change: (id, change) => {
        presses.push({ id, change })
        return answers.ask()
      },
      follow: (changed) => {
        tellCopies = changed
        return () => {}
      },
    },
  }
  return {
    sources,
    reads: reads.asked,
    standings: standings.asked,
    answers: answers.asked,
    presses,
    tell: () => act(async () => tell()),
    tellCopies: () => act(async () => tellCopies()),
  }
}

const connected = (account: string): NessaCloudStatus => ({
  state: "connected",
  account: { account, name: account },
})
const gatewayOf = (status: NessaCloudStatus): NessaCloudGateway => ({
  read: async () => status,
  signIn: async () => status,
  cancelSignIn: async () => status,
  disconnect: async () => ({ state: "disconnected" }),
  open: () => {},
  pollMs: 2000,
})
const newId = () => `press-${++ids}`
const render = (gateway: NessaCloudGateway, sources: CloudSources | undefined) =>
  act(async () =>
    root.render(
      <NessaCloudProvider gateway={gateway}>
        <CloudProvider sources={sources} newId={newId}>
          <NessaCloudRow />
        </CloudProvider>
      </NessaCloudProvider>,
    ),
  )
const row = (id: string) =>
  host.querySelector(`[data-setting="${id}"]`)?.textContent ?? ""
const meters = () =>
  host.querySelector("[data-cloud-usage]")?.getAttribute("data-cloud-usage")
const sync = () => host.querySelector<HTMLButtonElement>('[role="switch"]')
const button = (name: string) =>
  [...host.querySelectorAll("button")].filter((each) => each.textContent === name)
const rests = () => sync()?.getAttribute("aria-disabled") === "true"
const press = (target: HTMLElement | null | undefined) => act(async () => target?.click())

describe("plan and usage in Accounts", () => {
  it("[CLOUDPLAN-001|test|plan-line] names the plan usage answered, not the sign-in's", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    expect(row("nessa-cloud")).toContain("Connected as sam")
    expect(row("nessa-cloud")).not.toContain("Max")
    await part.reads[0]?.answer(usage)
    expect(row("nessa-cloud")).toContain("Connected as sam · Free plan")
    expect(row("nessa-cloud")).toContain("7 of 10")
  })

  it("[CLOUDPLAN-008|test|counted-artifacts] opens the artifacts a figure counts, and leaves Settings first", async () => {
    const part = cloud()
    const publish = {} as PublishSource
    const seen: unknown[] = []
    const stopLibrary = desktopEventBus.on("open-library", (at) => seen.push(at))
    await act(async () =>
      root.render(
        <LeaveSettings.Provider value={() => seen.push("left")}>
          <NessaCloudProvider gateway={gatewayOf(connected("sam"))}>
            <CloudProvider sources={{ ...part.sources, publish }} newId={newId}>
              <NessaCloudRow />
            </CloudProvider>
          </NessaCloudProvider>
        </LeaveSettings.Provider>,
      ),
    )
    const figure = (id: string) =>
      host.querySelector<HTMLButtonElement>(`[data-usage-figure="${id}"] button`)
    expect(figure("published")).toBeNull()
    await part.reads[0]?.answer(usage)
    await press(figure("published"))
    await press(figure("stored"))
    expect(seen).toEqual(["left", { where: "published" }, "left", { where: "synced" }])
    expect(figure("live")).toBeNull()
    stopLibrary()
  })

  it("[CLOUDPLAN-008|test|nothing-to-filter-by] opens nothing where the Library can't tell which artifacts count", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), { usage: part.sources.usage })
    await part.reads[0]?.answer(usage)
    expect(row("nessa-cloud")).toContain("7 of 10")
    expect(host.querySelectorAll("[data-usage-figure] button")).toHaveLength(0)
  })

  it("[CLOUDPLAN-001|test|no-usage-source] names no plan with no usage source", async () => {
    await render(gatewayOf(connected("sam")), undefined)
    expect(row("nessa-cloud")).toContain("Connected as sam")
    expect(row("nessa-cloud")).not.toContain("Max")
    expect(meters()).toBeUndefined()
    expect(sync()).toBeNull()
  })

  it("[CLOUDPLAN-003|test|another-environment] asks the environment whose account is shown, not the window's own", async () => {
    const own = cloud()
    const box = cloud()
    const gateways = { nessaCloud: gatewayOf(connected("maya")), cloud: box.sources }
    const source = { gatewaysOf: () => gateways } as unknown as SettingsEnvironments
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          <NessaCloudProvider gateway={gatewayOf(connected("sam"))}>
            <CloudProvider sources={own.sources} newId={newId}>
              <EnvironmentsProvider
                source={source}
                decisions={undefined}
                host={undefined as never}
                newId={newId}
              >
                <EnvironmentScope id="box">
                  <NessaCloudRow />
                </EnvironmentScope>
              </EnvironmentsProvider>
            </CloudProvider>
          </NessaCloudProvider>
        </Provider>,
      ),
    )
    expect(row("nessa-cloud")).toContain("Connected as maya")
    expect(own.reads).toHaveLength(0)
    await box.reads[0]?.answer(usage)
    expect(row("nessa-cloud")).toContain("Connected as maya · Free plan")
  })

  it("[CLOUDPLAN-003|test|disconnected] shows nothing of the account once it disconnects", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.answer(usage)
    await press(button("Disconnect")[0])
    expect(meters()).toBeUndefined()
    expect(sync()).toBeNull()
    expect(row("nessa-cloud")).not.toContain("7 of 10")
  })

  it("[CLOUDPLAN-003|test|another-account] never shows an answer asked for another account", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    const late = part.reads.at(-1)
    await render(gatewayOf(connected("maya")), part.sources)
    await late?.answer(usage)
    expect(row("nessa-cloud")).toContain("Connected as maya")
    expect(meters()).toBe("reading")
    await part.reads.at(-1)?.answer({ ...usage, publishedPages: { used: 2, most: 10 } })
    expect(row("nessa-cloud")).toContain("2 of 10")
  })

  it("[CLOUDPLAN-004|test|reading] keeps the figures' place while usage is read", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    expect(meters()).toBe("reading")
    expect(host.querySelectorAll('[data-slot="usage-meter"]')).toHaveLength(3)
    expect(
      host.querySelectorAll('[data-slot="usage-meter"]:not([aria-hidden])'),
    ).toHaveLength(0)
  })

  it("[CLOUDPLAN-004|test|failed-read] says why, and reads again when asked", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.refuse({ kind: "offline" })
    expect(row("nessa-cloud")).toContain("You’re offline.")
    await press(button("Try again")[0])
    await part.reads[1]?.answer(usage)
    expect(row("nessa-cloud")).toContain("7 of 10")
    expect(button("Try again")).toHaveLength(0)
  })

  it("[CLOUDPLAN-004|test|session-ended] offers Sign in, whose dialog stays until the sign-in ends, and reads again after it", async () => {
    const part = cloud()
    const before = connected("sam")
    let status = before
    const waiting: NessaCloudStatus = {
      ...before,
      signIn: { state: "waiting", url: "https://nessa.example/sign-in" },
    }
    const gateway = {
      ...gatewayOf(before),
      read: async () => status,
      signIn: async () => (status = waiting),
      cancelSignIn: async () => (status = before),
      open: vi.fn(),
    }
    await render(gateway, part.sources)
    await part.reads[0]?.refuse({ kind: "signed_out" })
    expect(row("nessa-cloud")).toContain("Your Nessa Cloud session expired.")
    expect(button("Try again")).toHaveLength(0)
    const dialog = () => document.querySelector('[data-nessa-cloud="dialog"]')
    await press(button("Sign in…")[0])
    expect(dialog()).not.toBeNull()
    await part.tell()
    await part.reads[1]?.refuse({ kind: "signed_out" })
    expect(dialog()).not.toBeNull()
    await press(document.querySelector<HTMLElement>('[data-nessa-cloud="continue"]'))
    expect(gateway.open).toHaveBeenCalledWith("https://nessa.example/sign-in")
    expect(document.querySelector('[data-nessa-cloud="waiting"]')).not.toBeNull()
    await press(button("Cancel")[0])
    expect(dialog()).not.toBeNull()
    await press(document.querySelector<HTMLElement>('[data-nessa-cloud="continue"]'))
    status = {
      state: "connected",
      account: { account: "sam", name: "sam" },
    }
    await act(async () => window.dispatchEvent(new Event("focus")))
    expect(dialog()).toBeNull()
    expect(meters()).toBe("reading")
    await part.reads.at(-1)?.answer(usage)
    expect(row("nessa-cloud")).toContain("Connected as sam · Free plan")
  })

  it("[CLOUDPLAN-004|test|failed-reread] keeps the last numbers when a later read fails", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.answer(usage)
    await part.tell()
    await part.reads[1]?.refuse({ kind: "unavailable" })
    expect(row("nessa-cloud")).toContain("7 of 10")
    expect(row("nessa-cloud")).toContain("Nessa Cloud didn’t answer.")
  })

  it("[CLOUDPLAN-004|test|said-once] says one outage once, and reads both again", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.refuse({ kind: "offline" })
    await part.standings[0]?.refuse({ kind: "offline" })
    expect(button("Try again")).toHaveLength(1)
    expect(row("cloud-sync")).not.toContain("offline")
    expect(sync()).toBeNull()
    await press(button("Try again")[0])
    await part.reads[1]?.answer(usage)
    await part.standings[1]?.answer(standing("up_to_date"))
    expect(sync()?.disabled).toBe(false)
    expect(sync()?.getAttribute("aria-checked")).toBe("true")
  })

  it("[CLOUDPLAN-002|test|at-the-limit] draws a full figure as full", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.answer({ ...usage, publishedPages: { used: 10, most: 10 } })
    const full = [...host.querySelectorAll("[data-usage-figure]")].filter((each) =>
      each.querySelector('[data-tone="bad"]'),
    )
    expect(full.map((each) => each.getAttribute("data-usage-figure"))).toEqual([
      "published",
    ])
  })

  it.each(["locked", "signed_out"] as const)(
    "[CLOUDPLAN-003|test|vault-locked] drops the numbers when a later read is refused as %s, and asks who is connected",
    async (kind) => {
      const part = cloud()
      let status = connected("sam")
      const read = vi.fn(async () => status)
      await render({ ...gatewayOf(status), read }, part.sources)
      await part.reads[0]?.answer(usage)
      status = { state: "locked" }
      await part.tell()
      await part.reads[1]?.refuse({ kind })
      expect(read).toHaveBeenCalledTimes(2)
      expect(meters()).toBeUndefined()
      expect(row("nessa-cloud")).not.toMatch(/7 of 10|Free plan/)
      expect(sync()).toBeNull()
    },
  )

  it("[CLOUDPLAN-003|test|vault-locked] keeps the numbers away while the account still reads as connected", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.answer(usage)
    await part.tell()
    await part.reads[1]?.refuse({ kind: "locked" })
    expect(row("nessa-cloud")).toContain("Nessa is locked.")
    expect(row("nessa-cloud")).not.toMatch(/7 of 10|Free plan/)
  })

  it("[CLOUDPLAN-003|test|another-account] drops one account's late answer when the connection turns to another in place", async () => {
    const part = cloud()
    let status = connected("sam")
    await render({ ...gatewayOf(status), read: async () => status }, part.sources)
    await part.reads[0]?.answer(usage)
    status = connected("maya")
    await part.tell()
    const late = part.reads.at(-1)
    await part.standings[0]?.refuse({ kind: "signed_out" })
    expect(row("nessa-cloud")).toContain("Connected as maya")
    await late?.answer(usage)
    expect(meters()).toBe("reading")
  })

  it("[CLOUDPLAN-003|test|vault-locked] asks who is connected after every such refusal, and after a read already running", async () => {
    const part = cloud()
    const status = connected("sam")
    const slow: (() => void)[] = []
    let hold = false
    const read = vi.fn(() =>
      hold
        ? new Promise<NessaCloudStatus>((resolve) => slow.push(() => resolve(status)))
        : Promise.resolve(status),
    )
    await render({ ...gatewayOf(status), read }, part.sources)
    await part.reads[0]?.refuse({ kind: "locked" })
    expect(read).toHaveBeenCalledTimes(2)
    hold = true
    await press(button("Try again")[0])
    await part.reads.at(-1)?.refuse({ kind: "locked" })
    expect(read).toHaveBeenCalledTimes(3)
    await part.standings.at(-1)?.refuse({ kind: "signed_out" })
    expect(read).toHaveBeenCalledTimes(3)
    await act(async () => slow[0]?.())
    expect(read).toHaveBeenCalledTimes(4)
  })

  it("[CLOUDPLAN-004|test|said-once] stays quiet about a read that is being asked again", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.refuse({ kind: "offline" })
    await part.standings[0]?.refuse({ kind: "offline" })
    button("Try again")[0]?.focus()
    await press(button("Try again")[0])
    await part.reads[1]?.answer(usage)
    expect(host.textContent).not.toContain("offline")
    expect(button("Try again")).toHaveLength(0)
    expect(
      document.activeElement?.contains(host.querySelector("[data-cloud-usage]")),
    ).toBe(true)
    expect(document.activeElement).not.toBe(document.body)
    await part.standings[1]?.refuse({ kind: "offline" })
    expect(row("cloud-sync")).toContain("You’re offline.")
  })

  it("[CLOUDPLAN-003|test|vault-locked] keeps a failed Disconnect's reason, and still asks who is connected", async () => {
    const part = cloud()
    const status = connected("sam")
    const read = vi.fn(async () => status)
    let fail = () => {}
    const disconnect = () =>
      new Promise<NessaCloudStatus>((_, reject) => (fail = () => reject(new Error())))
    await render({ ...gatewayOf(status), read, disconnect }, part.sources)
    await part.reads[0]?.answer(usage)
    await press(button("Disconnect")[0])
    await part.tell()
    await part.reads[1]?.refuse({ kind: "signed_out" })
    expect(read).toHaveBeenCalledTimes(1)
    await act(async () => fail())
    expect(read).toHaveBeenCalledTimes(2)
    expect(row("nessa-cloud")).toContain("could not be disconnected")
  })
})

describe("the sync switch", () => {
  async function opened(state: CopiesStanding["state"]) {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.answer(usage)
    await part.standings[0]?.answer(standing(state))
    return part
  }

  it("[CLOUDPLAN-005|test|turn-off] sends once and rests until a later read", async () => {
    const part = await opened("up_to_date")
    await press(sync())
    expect(part.presses).toEqual([
      { id: "press-1", change: { kind: "keep_all", on: false } },
    ])
    expect(rests()).toBe(true)
    expect(sync()?.getAttribute("aria-checked")).toBe("false")
    await part.answers[0]?.answer()
    expect(rests()).toBe(true)
    await part.standings[1]?.answer(standing("off"))
    expect(rests()).toBe(false)
    expect(sync()?.getAttribute("aria-checked")).toBe("false")
  })

  it("[CLOUDPLAN-005|test|vault-declined] sends nothing when the vault stays locked", async () => {
    const part = await opened("off")
    vault.opens = false
    await press(sync())
    expect(part.presses).toEqual([])
    expect(rests()).toBe(false)
    expect(sync()?.getAttribute("aria-checked")).toBe("false")
  })

  it("[CLOUDPLAN-005|test|refused] says why and shows the real state", async () => {
    const part = await opened("off")
    await press(sync())
    await part.answers[0]?.refuse({ kind: "offline" })
    await part.standings[1]?.answer(standing("off"))
    expect(row("cloud-sync")).toContain("You’re offline. Syncing didn’t change.")
    expect(sync()?.getAttribute("aria-checked")).toBe("false")
    await part.tellCopies()
    await part.standings.at(-1)?.answer(standing("off"))
    expect(row("cloud-sync")).not.toContain("offline")
  })

  it("[CLOUDPLAN-005|test|refused] offers the read, not the press, when the state is unread too", async () => {
    const part = await opened("off")
    await press(sync())
    await part.answers[0]?.refuse({ kind: "offline" })
    await part.standings[1]?.refuse({ kind: "offline" })
    expect(row("cloud-sync")).toContain("You’re offline. Syncing didn’t change.")
    await press(button("Try again")[0])
    expect(part.presses).toHaveLength(1)
    expect(part.standings).toHaveLength(3)
  })

  it("[CLOUDPLAN-005|test|lost-answer] offers the same change again when its answer was lost", async () => {
    const part = await opened("off")
    await press(sync())
    await part.answers[0]?.refuse({ kind: "unanswered" })
    expect(sync()).toBeNull()
    expect(row("cloud-sync")).toContain("may not have changed")
    await press(button("Try again")[0])
    expect(part.presses.map((each) => each.id)).toEqual(["press-1", "press-1"])
    await part.answers[1]?.answer()
    await part.standings.at(-1)?.answer(standing("copying"))
    expect(sync()?.getAttribute("aria-checked")).toBe("true")
  })

  it("[CLOUDPLAN-005|test|unread] draws no switch before the state is known", async () => {
    const part = cloud()
    await render(gatewayOf(connected("sam")), part.sources)
    await part.reads[0]?.answer(usage)
    expect(sync()).toBeNull()
    await part.standings[0]?.refuse({ kind: "unavailable" })
    expect(sync()).toBeNull()
    expect(row("cloud-sync")).toContain("Nessa Cloud didn’t answer.")
    await press(button("Try again")[0])
    await part.standings[1]?.answer(standing("up_to_date"))
    expect(sync()?.getAttribute("aria-checked")).toBe("true")
  })

  it("[CLOUDPLAN-005|test|vault-asked] asks the vault once and sends one change however often it is pressed", async () => {
    const part = await opened("off")
    const opens: ((opened: boolean) => void)[] = []
    vault.asks = () => new Promise<boolean>((resolve) => opens.push(resolve))
    await press(sync())
    expect(rests()).toBe(true)
    await press(sync())
    expect(opens).toHaveLength(1)
    vault.asks = undefined
    await act(async () => opens[0]?.(true))
    expect(part.presses).toHaveLength(1)
  })

  it("[CLOUDPLAN-005|test|vault-asked] asks the vault before sending a lost change again", async () => {
    const part = await opened("off")
    await press(sync())
    await part.answers[0]?.refuse({ kind: "unanswered" })
    vault.opens = false
    await press(button("Try again")[0])
    expect(part.presses).toHaveLength(1)
    vault.opens = true
    await press(button("Try again")[0])
    expect(part.presses).toHaveLength(2)
  })

  it("[CLOUDPLAN-005|test|refused] forgets the refusal once Try again reads the state", async () => {
    const part = await opened("off")
    await press(sync())
    await part.answers[0]?.refuse({ kind: "offline" })
    await part.standings.at(-1)?.refuse({ kind: "offline" })
    await press(button("Try again")[0])
    await part.standings.at(-1)?.answer(standing("off"))
    expect(row("cloud-sync")).not.toMatch(/offline|didn’t change/)
    expect(rests()).toBe(false)
  })

  it("[CLOUDPLAN-005|test|keeps-focus] keeps the keyboard on the row's control throughout", async () => {
    const part = await opened("off")
    sync()?.focus()
    await press(sync())
    expect(document.activeElement).toBe(sync())
    await part.answers[0]?.refuse({ kind: "unanswered" })
    expect(document.activeElement).toBe(button("Try again")[0])
    await press(button("Try again")[0])
    await part.answers[1]?.answer()
    await part.standings.at(-1)?.answer(standing("copying"))
    expect(document.activeElement).toBe(sync())
  })

  it("[CLOUDPLAN-005|test|cloud-full] says when Nessa Cloud is full", async () => {
    await opened("full")
    expect(row("cloud-sync")).toContain("Your Nessa Cloud storage is full.")
    expect(sync()?.getAttribute("aria-checked")).toBe("true")
  })
})

describe("turning syncing on without a key", () => {
  async function turnedOn(refusal?: CloudRefusal) {
    const part = cloud()
    const made: string[] = []
    const accountKey: AccountKeySource = {
      devices: async () => [],
      followDevices: () => () => {},
      standing: async () =>
        made.length > 0 && !refusal
          ? { kind: "open", servers: "only_me", requests: [] }
          : { kind: "none" },
      follow: () => () => {},
      change: async (_id, { kind }) => {
        made.push(kind)
        if (refusal) throw new CloudRefused(refusal)
      },
    }
    await render(gatewayOf(connected("sam")), { ...part.sources, accountKey })
    await part.standings[0]?.answer(standing("off"))
    await press(sync())
    await act(async () => new Promise((done) => setTimeout(done)))
    if (vault.opens) {
      expect(made).toEqual([])
      await press(
        [...document.querySelectorAll("button")].find(
          (each) => each.textContent === "I understand",
        ),
      )
      await act(async () => new Promise((done) => setTimeout(done)))
    }
    return { part, made }
  }

  it("[ACCOUNTKEY-013|test|sync-turned-on] makes the key before anything is synced", async () => {
    const { part, made } = await turnedOn()
    expect(made).toEqual(["create"])
    expect(part.presses.map(({ change }) => change)).toEqual([
      { kind: "keep_all", on: true },
    ])
  })

  it("[ACCOUNTKEY-013|test|no-key-no-sync] syncs nothing when no key was made", async () => {
    const { part } = await turnedOn({ kind: "paused" })
    expect(document.body.textContent).toContain("Nessa couldn’t make your key")
    expect(rests()).toBe(true)
    await press(
      [...document.querySelectorAll("button")].find(
        (each) => each.textContent === "Close",
      ),
    )
    expect(part.presses).toEqual([])
    expect(rests()).toBe(false)
    expect(sync()?.getAttribute("aria-checked")).toBe("false")
  })

  it("[ACCOUNTKEY-013|test|vault-stays-locked] leaves the switch off when the vault stays locked", async () => {
    vault.opens = false
    const { part, made } = await turnedOn()
    expect([...made, ...part.presses]).toEqual([])
    expect(rests()).toBe(false)
  })
})

describe("who can unlock things in Accounts", () => {
  it("[ACCOUNTKEY-003|test|sign-in-renewed] keeps a change whose answer was lost when the sign-in is renewed", async () => {
    let again = false
    const gateway: NessaCloudGateway = {
      ...gatewayOf(connected("sam")),
      read: async () => ({
        ...connected("sam"),
        ...(again
          ? { signIn: { state: "waiting", url: "https://nessa.example/sign-in" } }
          : {}),
      }),
    }
    const part = cloud()
    const sent: string[] = []
    const accountKey: AccountKeySource = {
      devices: async () => [],
      followDevices: () => () => {},
      standing: async () => ({ kind: "open", servers: "servers", requests: [] }),
      follow: () => () => {},
      change: async (id) => {
        sent.push(id)
        throw new CloudRefused({ kind: "unanswered" })
      },
    }
    await render(gateway, { ...part.sources, accountKey })
    const before = row("who-can-unlock")
    await act(async () => {
      const trigger = host.querySelector<HTMLElement>("[data-choice-trigger]")
      trigger?.focus()
      trigger?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
      )
    })
    await press(
      [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
        (each) => each.textContent === "Only me",
      ),
    )
    const lost = row("who-can-unlock")
    expect(lost).not.toBe(before)
    again = true
    const reads = part.reads.length
    await part.reads[0]?.refuse({ kind: "signed_out" })
    again = false
    await act(async () => window.dispatchEvent(new Event("focus")))
    expect(part.reads.length).toBeGreaterThan(reads)
    expect(row("who-can-unlock")).toBe(lost)
    expect(sent).toHaveLength(1)
  })
})
