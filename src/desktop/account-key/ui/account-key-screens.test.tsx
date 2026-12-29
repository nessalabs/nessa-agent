// @vitest-environment jsdom
import { act, type ReactNode } from "react"
import { Dialog } from "@nessa-ui/react/dialog"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  CloudProvider,
  CloudRefused,
  CloudSourcesOf,
  type AccountKeyChange,
  type AccountKeySource,
  type AccountKeyStanding,
  type KeyDevice,
  type KeyRequest,
} from "../../cloud"
import {
  inMemoryAccountKey,
  sampleNumber,
  sampleRecoveryCode,
} from "../../cloud/adapters/in-memory/in-memory-account-key"
import { standInWorld, testNow } from "../../cloud/testing/stand-in-world"
import { ClockProvider } from "../../../clock"
import { VaultProvider } from "../../../vault"
import { VaultDialog } from "../../../vault/ui/dialog"
import { PretendVault, pretendCode } from "../../../vault/testing/pretend-vault"
import { SecurityTab } from "../../settings/ui/security-tab"
import { AccountKeyApprovals } from ".."
import { WhoCanUnlockRow } from "./who-can-unlock-row"

let host: HTMLElement
let root: Root
let ids = 0
let vault: PretendVault
beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  ids = 0
  vault = new PretendVault("7391")
  vault.state = "unlocked"
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

async function shows(
  seed: AccountKeyStanding,
  wrap = (s: AccountKeySource) => s,
  others: readonly KeyDevice[] = [],
  above?: ReactNode,
) {
  const world = standInWorld()
  const inner = inMemoryAccountKey(seed, world.ports, undefined, others)
  const sent: { id: string; change: AccountKeyChange }[] = []
  const accountKey = wrap({
    standing: inner.standing,
    devices: inner.devices,
    followDevices: inner.followDevices,
    follow: inner.follow,
    change: (id, change) => {
      sent.push({ id, change })
      return inner.change(id, change)
    },
  })
  const sources = { accountKey, vaultHere: () => true }
  const newId = () => `id-${++ids}`
  await act(async () =>
    root.render(
      <ClockProvider now={() => testNow} elapsed={() => 0}>
        <VaultProvider dialog={VaultDialog} source={vault}>
          <CloudProvider sources={sources} newId={newId}>
            <AccountKeyApprovals sources={sources}>
              <WhoCanUnlockRow account="me" />
              {above}
            </AccountKeyApprovals>
          </CloudProvider>
        </VaultProvider>
      </ClockProvider>,
    ),
  )
  await rest()
  return { inner, sent, pass: () => act(async () => world.passTime()) }
}

const rest = () => act(async () => vi.advanceTimersByTimeAsync(500))
const losing =
  (lost: () => boolean, kind: "unanswered" | "offline" = "unanswered") =>
  (source: AccountKeySource): AccountKeySource => ({
    ...source,
    change: async (id, change) => {
      await source.change(id, change)
      if (lost()) throw new CloudRefused({ kind })
    },
  })
const said = () => document.body.textContent ?? ""
const dialog = () => document.querySelector('[role="dialog"]')
function button(name: string): HTMLButtonElement | undefined {
  return [...document.querySelectorAll("button")].find(
    (each) => each.textContent?.trim() === name,
  )
}
async function press(name: string) {
  const found = button(name)
  if (!found || found.disabled) throw new Error(`No button to press: ${name}`)
  await act(async () => found.click())
}
async function choose(name: string) {
  const trigger = document.querySelector<HTMLElement>("[data-choice-trigger]")
  await act(async () => {
    trigger?.focus()
    trigger?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  const item = [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find(
    (each) => each.textContent === name,
  )
  if (!item) throw new Error(`No choice: ${name}`)
  await act(async () => item.click())
}
async function type(value: string, within = dialog()) {
  const field = within?.querySelector<HTMLInputElement>("input")
  if (!field) throw new Error("No field")
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      value,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

const onlyMe: AccountKeyStanding = { kind: "open", servers: "only_me", requests: [] }
const locked: AccountKeyStanding = {
  kind: "locked",
  version: 1,
  devices: ["MacBook Pro"],
}
const request = (requestId: string, name: string, number: string): KeyRequest => ({
  requestId,
  name,
  number,
  at: testNow,
  until: testNow + 60_000,
})
const air = request("air", "MacBook Air", "418207")
const mini = request("mini", "Mac mini", "550123")
const servers = "Me and Nessa"

describe("letting Nessa's servers in", () => {
  it("ACCOUNTKEY-001 allow-asks-first: sends nothing until Allow", async () => {
    const { sent, inner } = await shows(onlyMe)
    await choose(servers)
    expect(said()).toContain("no longer end-to-end encrypted")
    expect(sent).toEqual([])
    await press("Allow")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "let_servers_unlock", understood: true },
    ])
    expect(await inner.standing()).toMatchObject({ servers: "servers" })
    expect(said()).toContain("Our servers can unlock them")
  })

  it("ACCOUNTKEY-001 closing-allows-nothing: Cancel leaves it at only me", async () => {
    const { sent } = await shows(onlyMe)
    await choose(servers)
    await press("Cancel")
    expect(dialog()).toBeNull()
    expect(sent).toEqual([])
    expect(said()).toContain("Nessa can’t read them")
  })

  it("ACCOUNTKEY-002 still-locking-out: going back says they can still unlock things", async () => {
    await shows({ ...onlyMe, servers: "servers" })
    await choose("Only me")
    expect(said()).toContain("may still be able to unlock your things")
    expect(said()).not.toContain("Nessa can’t read them")
  })

  it("ACCOUNTKEY-003 lost-answer: says so and sends the same id again", async () => {
    let lose = true
    const { sent } = await shows(onlyMe, (inner) => ({
      ...inner,
      change: async (id, change) => {
        await inner.change(id, change)
        if (!lose) return
        lose = false
        throw new CloudRefused({ kind: "unanswered" })
      },
    }))
    await choose(servers)
    await press("Allow")
    expect(said()).toContain("servers may be able to unlock")
    await press("Try again")
    expect(sent.map(({ id }) => id)).toEqual(["id-1", "id-1"])
    expect(said()).toContain("Our servers can unlock them")
  })
})

describe("opening things on a new computer", () => {
  it("ACCOUNTKEY-004 ask-and-compare: opens after the numbers match and the other device approves", async () => {
    const { pass, sent } = await shows(locked)
    await press("Open them…")
    await press("Ask my devices")
    expect(said()).toContain("Open Nessa on MacBook Pro")
    await pass()
    expect(document.querySelector("[data-account-key-number]")).not.toBeNull()
    expect(button("Yes, it’s the same")?.disabled).toBe(true)
    await rest()
    await press("Yes, it’s the same")
    expect(sent.at(-1)?.change).toMatchObject({ kind: "confirm", number: sampleNumber })
    expect(said()).toContain("Now approve it on MacBook Pro")
    await pass()
    expect(dialog()).toBeNull()
    expect(said()).toContain("Nessa can’t read them")
  })

  it("ACCOUNTKEY-004 different-number: stops asking and does not call it unanswered", async () => {
    const { pass, sent } = await shows(locked)
    await press("Open them…")
    await press("Ask my devices")
    await pass()
    await rest()
    await press("No, it’s different")
    expect(sent.at(-1)?.change).toEqual({ kind: "stop_asking" })
    expect(button("Ask my devices")).toBeDefined()
    expect(document.querySelector('[role="alert"]')).toBeNull()
  })

  it("ACCOUNTKEY-006 wrong-code, code-opens: corrects a wrong code, and closing forgets it", async () => {
    await shows(locked)
    await press("Open them…")
    await press("Use recovery code")
    await type("WRONG")
    await press("Open")
    expect(said()).toContain("That’s not your recovery code")
    await press("Back")
    await press("Use recovery code")
    expect(document.querySelector<HTMLInputElement>('[role="dialog"] input')?.value).toBe(
      "",
    )
    expect(document.querySelector('[role="alert"]')).toBeNull()
    await type(sampleRecoveryCode)
    await press("Open")
    expect(dialog()).toBeNull()
    expect(said()).toContain("Nessa can’t read them")
  })
})

describe("letting Nessa help", () => {
  it("ACCOUNTKEY-021 settings: asks first, then says that Nessa can open them, and can be turned off", async () => {
    const { sent } = await shows({ ...onlyMe, nessaHelps: false })
    expect(said()).toContain("Nessa can’t read them")
    await choose("Me and Nessa")
    expect(said()).toContain("so can anyone signed in as you")
    expect(sent).toEqual([])
    await press("Allow")
    expect(said()).toContain("Nessa can open them too")
    await choose("Only me")
    expect(said()).toContain("Nessa can’t read them")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "let_nessa_help", understood: true },
      { kind: "stop_nessa_help" },
    ])
  })

  it("ACCOUNTKEY-021 opens-here: opens them on a new computer in one press", async () => {
    const { sent } = await shows({ ...locked, nessaHelps: true })
    await press("Open them…")
    await press("Open with Nessa")
    expect(sent.map(({ change }) => change)).toEqual([{ kind: "open_with_nessa" }])
    expect(dialog()).toBeNull()
    expect(said()).toContain("Nessa can open them too")
  })

  it("ACCOUNTKEY-021 not-chosen: offers no way in through Nessa", async () => {
    await shows({ ...locked, nessaHelps: false })
    await press("Open them…")
    expect(button("Open with Nessa")).toBeUndefined()
    expect(button("Ask my devices")).toBeDefined()
  })

  it("ACCOUNTKEY-021 each-opening: the list says which device Nessa let in, and when", async () => {
    const other: KeyDevice = {
      deviceId: "b",
      name: "Mac mini",
      kind: "computer",
      here: false,
      opens: true,
      signedIn: true,
      nessaLetInAt: testNow,
    }
    await shows({ ...onlyMe, nessaHelps: true }, undefined, [other])
    await press("See all…")
    await rest()
    expect(said()).toMatch(
      /Let in by Nessa on [A-Z][a-z]{2} \d+$|Let in by Nessa on [A-Z][a-z]{2} \d+[^,\d]/,
    )
    await press("Remove…")
    expect(said()).toContain("Nessa can’t open your things after this until")
  })
})

describe("starting over", () => {
  it("ACCOUNTKEY-020 start-over: says what is deleted first, and sends nothing before the answer", async () => {
    const { sent } = await shows(locked)
    await press("Open them…")
    await press("Use recovery code")
    await press("I lost it")
    expect(said()).toContain("every page that isn’t public")
    expect(said()).toContain("What’s on your computers stays")
    expect(button("Delete and start over")?.disabled).toBe(true)
    await press("Back")
    await press("I lost it")
    await rest()
    expect(sent).toEqual([])
    await press("Delete and start over")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "start_over", version: 1, understood: true },
    ])
    expect(dialog()).toBeNull()
    expect(said()).toContain("Nessa can’t read them")
  })

  it("ACCOUNTKEY-020 lost-answer: goes on under the same id", async () => {
    let lose = true
    const { sent } = await shows(locked, (source) => ({
      ...source,
      change: async (id, change) => {
        if (lose) {
          lose = false
          throw new CloudRefused({ kind: "unanswered" })
        }
        await source.change(id, change)
      },
    }))
    await press("Open them…")
    await press("Use recovery code")
    await press("I lost it")
    await rest()
    await press("Delete and start over")
    expect(said()).toContain("Nessa Cloud didn’t answer")
    await press("Try again")
    expect(sent.map(({ id }) => id)).toEqual(["id-1"])
    expect(dialog()).toBeNull()
  })
})

describe("when Nessa Cloud can't be reached", () => {
  it("ACCOUNTKEY-006 wrong-code-after-lost-answer: the code can still be corrected", async () => {
    let lose = true
    await shows(locked, (source) => ({
      ...source,
      change: async (id, change) => {
        if (lose) {
          lose = false
          throw new CloudRefused({ kind: "unanswered" })
        }
        await source.change(id, change)
      },
    }))
    await press("Open them…")
    await press("Use recovery code")
    await type("WRONG")
    await press("Open")
    await press("Try again")
    expect(said()).toContain("That’s not your recovery code")
    await type(sampleRecoveryCode)
    await press("Open")
    expect(dialog()).toBeNull()
    expect(said()).toContain("Nessa can’t read them")
  })

  it("ACCOUNTKEY-004 names-unknown: asks the other devices also when their names are not known here", async () => {
    await shows({ kind: "locked", version: 1, devices: [] })
    await press("Open them…")
    expect(said()).toContain("Approve this computer on one of your other devices")
    await press("Ask my devices")
    expect(said()).toContain("It will show a number to compare.")
  })

  it("ACCOUNTKEY-004 nobody-answered: says so when the ask ends by itself", async () => {
    const { inner } = await shows(locked)
    await press("Open them…")
    await press("Ask my devices")
    await act(async () => inner.change("other", { kind: "stop_asking" }))
    expect(said()).toContain("None of your devices let this computer in")
  })

  it("offers to read again when the dialog's first read fails", async () => {
    let offline = false
    await shows(locked, (source) => ({
      ...source,
      standing: async () => {
        if (offline) throw new CloudRefused({ kind: "offline" })
        return source.standing()
      },
    }))
    offline = true
    await press("Open them…")
    expect(dialog()?.textContent).toContain("You’re offline")
    offline = false
    await press("Try again")
    expect(button("Ask my devices")).toBeDefined()
  })

  it("ACCOUNTKEY-001 failed-read-sends-nothing: only offers to read again", async () => {
    const { sent } = await shows(onlyMe, (source) => ({
      ...source,
      standing: async () => {
        throw new CloudRefused({ kind: "offline" })
      },
    }))
    expect(document.querySelector("[data-choice-trigger]")).toBeNull()
    await press("Try again")
    expect(sent).toEqual([])
  })
})

describe("approving another computer", () => {
  it("ACCOUNTKEY-005 approve, later-request-waits: answers the request on the screen, then shows the next", async () => {
    const { sent } = await shows({ ...onlyMe, requests: [air, mini] })
    expect(said()).toContain("Approve MacBook Air?")
    expect(document.activeElement).toBe(dialog())
    await press("Approve")
    expect(sent.at(-1)?.change).toEqual({
      kind: "approve",
      requestId: "air",
      number: "418207",
    })
    expect(said()).toContain("Approve Mac mini?")
    expect(button("Approve")?.disabled).toBe(true)
    await rest()
    expect(button("Approve")?.disabled).toBe(false)
  })

  it("ACCOUNTKEY-005 turn-away: Not me lets nobody in", async () => {
    const { sent } = await shows({ ...onlyMe, requests: [air] })
    await press("Not me")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "turn_away", requestId: "air" },
    ])
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-005 put-off: closing decides nothing, and the row opens it again", async () => {
    const { sent } = await shows({ ...onlyMe, requests: [air] })
    const close = document.querySelector<HTMLElement>('[aria-label="Close"]')
    await act(async () => close?.click())
    expect(dialog()).toBeNull()
    expect(sent).toEqual([])
    await press("Review…")
    expect(said()).toContain("Approve MacBook Air?")
  })

  it("ACCOUNTKEY-005 another-gateway: Settings for another gateway approves there, not in this window's own", async () => {
    const world = standInWorld()
    const own = inMemoryAccountKey(onlyMe, world.ports)
    const other = inMemoryAccountKey({ ...onlyMe, requests: [air] }, world.ports)
    const ownSources = { accountKey: { ...own, change: vi.fn(own.change) } }
    const otherSources = { accountKey: other }
    const newId = () => `id-${++ids}`
    await act(async () =>
      root.render(
        <VaultProvider dialog={VaultDialog} source={vault}>
          <CloudProvider sources={ownSources} newId={newId}>
            <AccountKeyApprovals sources={ownSources}>
              <CloudSourcesOf sources={otherSources}>
                <WhoCanUnlockRow account="me" />
              </CloudSourcesOf>
            </AccountKeyApprovals>
          </CloudProvider>
        </VaultProvider>,
      ),
    )
    expect(dialog()).toBeNull()
    await press("Review…")
    await rest()
    await press("Approve")
    expect(await other.standing()).toMatchObject({ requests: [] })
    expect(ownSources.accountKey.change).not.toHaveBeenCalled()
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-005 own-gateway: a request to the workspace's gateway never appears by itself", async () => {
    const world = standInWorld()
    const own = { accountKey: inMemoryAccountKey(onlyMe, world.ports) }
    const chosen = {
      accountKey: inMemoryAccountKey({ ...onlyMe, requests: [air] }, world.ports),
    }
    const newId = () => `id-${++ids}`
    await act(async () =>
      root.render(
        <VaultProvider dialog={VaultDialog} source={vault}>
          <CloudProvider sources={chosen} newId={newId}>
            <AccountKeyApprovals sources={own}>{null}</AccountKeyApprovals>
          </CloudProvider>
        </VaultProvider>,
      ),
    )
    expect(dialog()).toBeNull()
    await act(async () =>
      root.render(
        <VaultProvider dialog={VaultDialog} source={vault}>
          <CloudProvider sources={own} newId={newId}>
            <AccountKeyApprovals sources={chosen}>{null}</AccountKeyApprovals>
          </CloudProvider>
        </VaultProvider>,
      ),
    )
    expect(dialog()?.textContent).toContain("MacBook Air")
  })

  it("ACCOUNTKEY-005 ended-request-closes: a request that ended leaves the screen", async () => {
    const { inner } = await shows({ ...onlyMe, requests: [air] })
    await act(async () => inner.change("other", { kind: "turn_away", requestId: "air" }))
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-005 lost-approval: keeps the lost answer with the computer it was for", async () => {
    let lose = true
    const { sent, inner } = await shows(
      { ...onlyMe, requests: [air, mini] },
      losing(() => {
        const now = lose
        lose = false
        return now
      }),
    )
    await press("Approve")
    expect(await inner.standing()).toMatchObject({ requests: [mini] })
    expect(said()).toContain("Approve MacBook Air?")
    expect(said()).toContain("didn’t answer. Try again.")
    await press("Try again")
    expect(sent.map(({ id }) => id)).toEqual(["id-1", "id-1"])
    expect(said()).toContain("Approve Mac mini?")
  })

  it("ACCOUNTKEY-005 no-longer-asking: says which computer stopped, before showing the next", async () => {
    await shows({ ...onlyMe, requests: [air, mini] }, (source) => ({
      ...source,
      change: async (id) => {
        await source.change(`${id}-gone`, { kind: "turn_away", requestId: "air" })
        throw new CloudRefused({ kind: "gone" })
      },
    }))
    await press("Approve")
    expect(said()).toContain("Approve MacBook Air?")
    expect(said()).toContain("MacBook Air is no longer asking")
    await press("Close")
    expect(said()).toContain("Approve Mac mini?")
  })

  it("ACCOUNTKEY-005 locked-vault: asks for the password above the approval, then approves", async () => {
    const { sent } = await shows({ ...onlyMe, requests: [air] })
    vault.state = "locked"
    await press("Approve")
    expect(sent).toEqual([])
    const [approval, password] = document.querySelectorAll('[role="dialog"]')
    const layer = document.querySelector(".account-key-layer")
    expect(layer?.contains(approval ?? null)).toBe(true)
    expect(layer?.contains(password ?? null)).toBe(true)
    await type("7391", password)
    await press("Unlock")
    expect(sent.map(({ change }) => change.kind)).toEqual(["approve"])
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-005 above-an-open-screen: is not hidden from screen readers when a dialog is already open", async () => {
    let requests: readonly KeyRequest[] = []
    const tells: (() => void)[] = []
    await shows(
      onlyMe,
      (source) => ({
        ...source,
        standing: async () => ({ ...onlyMe, requests }),
        follow: (changed) => {
          tells.push(changed)
          return source.follow(changed)
        },
      }),
      [],
      <Dialog open title="An open artifact" onOpenChange={() => {}}>
        A page
      </Dialog>,
    )
    const hiddenBy = (found: Element | null | undefined) =>
      found?.closest("[aria-hidden=true]") ?? null
    expect(document.querySelector("[aria-hidden=true]")).not.toBeNull()
    requests = [air]
    await act(async () => tells.forEach((tell) => tell()))
    await rest()
    const approval = document.querySelector("[data-account-key-approve]")
    expect(approval).not.toBeNull()
    expect(hiddenBy(approval)).toBeNull()
    vault.state = "locked"
    await press("Approve")
    expect(hiddenBy(document.querySelector("[data-vault-dialog]"))).toBeNull()
    expect(hiddenBy(document.querySelector("[data-account-key-approve]"))).not.toBeNull()
  })

  it("ACCOUNTKEY-005 unread-approval: can be read again or closed when the read after it fails", async () => {
    let offline = false
    await shows({ ...onlyMe, requests: [air] }, (source) => ({
      ...source,
      standing: async () => {
        if (offline) throw new CloudRefused({ kind: "offline" })
        return source.standing()
      },
      change: async (id, change) => {
        await source.change(id, change)
        offline = true
      },
    }))
    await press("Approve")
    expect(dialog()?.textContent).toContain("You’re offline")
    offline = false
    await press("Try again")
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-005 signed-out: leaves the screen, so the person can sign in again", async () => {
    let signedOut = false
    const { inner } = await shows({ ...onlyMe, requests: [air] }, (source) => ({
      ...source,
      standing: async () => {
        if (signedOut) throw new CloudRefused({ kind: "signed_out" })
        return source.standing()
      },
      change: async (id, change) => {
        await source.change(id, change)
        signedOut = true
      },
    }))
    await press("Approve")
    expect(await inner.standing()).toMatchObject({ requests: [] })
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-005 signed-in-again: a lost answer from before the sign-out hides no later request", async () => {
    let signedOut = false
    const { inner } = await shows({ ...onlyMe, requests: [air] }, (source) => ({
      ...source,
      standing: async () => {
        if (signedOut) throw new CloudRefused({ kind: "signed_out" })
        return source.standing()
      },
      change: async () => {
        signedOut = true
        throw new CloudRefused({ kind: "unanswered" })
      },
    }))
    await press("Approve")
    expect(dialog()).toBeNull()
    signedOut = false
    await act(async () =>
      inner.change("other", { kind: "let_servers_unlock", understood: true }),
    )
    expect(dialog()?.textContent).toContain("MacBook Air")
  })

  it("ACCOUNTKEY-005 ended-after-refusal: closes a refused approval whose request ended", async () => {
    const { inner } = await shows({ ...onlyMe, requests: [air] }, (source) => ({
      ...source,
      change: async () => {
        throw new CloudRefused({ kind: "offline" })
      },
    }))
    await press("Approve")
    expect(dialog()?.textContent).toContain("You’re offline")
    await act(async () => inner.change("other", { kind: "turn_away", requestId: "air" }))
    expect(dialog()).toBeNull()
  })
})

const replaced: AccountKeyStanding = { kind: "replaced", version: 2 }
const closes = () =>
  act(async () => document.querySelector<HTMLElement>('[aria-label="Close"]')?.click())
const checkRow = () => document.querySelector('[data-setting="who-can-unlock"]')

describe("a key somebody replaced", () => {
  it("ACCOUNTKEY-014 it-was-me: asks by itself, and a yes goes on with the new key", async () => {
    const { sent } = await shows(replaced)
    expect(said()).toContain("Did you replace your key?")
    await press("Yes, it was me")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "accept_replaced", version: 2 },
    ])
    expect(dialog()).toBeNull()
    expect(checkRow()?.textContent).toContain("Nessa can’t read them")
  })

  it("ACCOUNTKEY-014 put-off: closing decides nothing, and the row asks again", async () => {
    const { sent } = await shows(replaced)
    await closes()
    expect(dialog()).toBeNull()
    expect(checkRow()?.textContent).toContain("replaced the key")
    await press("Check…")
    await rest()
    expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1)
    await closes()
    expect(dialog()).toBeNull()
    expect(sent).toEqual([])
  })

  it("ACCOUNTKEY-014 take-it-back: the recovery code takes it back, and a wrong one can be corrected", async () => {
    const { sent } = await shows(replaced)
    await press("No, take it back")
    await type("WRONG")
    await press("Take it back")
    expect(said()).toContain("That code doesn’t fit")
    await type(sampleRecoveryCode)
    await press("Take it back")
    expect(sent.at(-1)?.change).toEqual({
      kind: "use_recovery_code",
      code: sampleRecoveryCode,
    })
    expect(dialog()).toBeNull()
    expect(checkRow()?.textContent).toContain("Nessa can’t read them")
  })

  it("ACCOUNTKEY-014 replaced-again: a yes that was lost is never sent for a newer key", async () => {
    let now: AccountKeyStanding = replaced
    let tell = () => {}
    const { sent } = await shows(replaced, (inner) => ({
      devices: inner.devices,
      followDevices: inner.followDevices,
      standing: async () => now,
      follow: (changed) => {
        const stop = inner.follow(changed)
        tell = changed
        return stop
      },
      change: async (id, change) => {
        await inner.change(id, change).catch(() => undefined)
        throw new CloudRefused({ kind: "unanswered" })
      },
    }))
    await press("Yes, it was me")
    expect(button("Try again")).toBeDefined()
    now = { kind: "replaced", version: 3 }
    await act(async () => tell())
    expect(said()).toContain("replaced once more")
    expect(button("Try again")).toBeUndefined()
    expect(button("Yes, it was me")?.disabled).toBe(true)
    await rest()
    await press("Yes, it was me")
    expect(sent.map(({ id, change }) => [id, change])).toEqual([
      ["id-1", { kind: "accept_replaced", version: 2 }],
      ["id-2", { kind: "accept_replaced", version: 3 }],
    ])
  })

  it("ACCOUNTKEY-014 left-out: a yes to a key without this computer leads on to opening things here", async () => {
    let now: AccountKeyStanding = replaced
    await shows(replaced, (inner) => ({
      ...inner,
      standing: async () => now,
      change: async () => {
        now = locked
      },
    }))
    await press("Yes, it was me")
    expect(said()).toContain("Open your things on this computer")
    expect(button("Ask my devices")?.disabled).toBe(false)
  })
})

describe("a replaced key beside other dialogs", () => {
  const dialogs = () => document.querySelectorAll('[role="dialog"]').length
  let waits = false
  beforeEach(() => void (waits = false))
  function told(first: AccountKeyStanding) {
    let now = first
    const tells = new Set<() => void>()
    const tries: string[] = []
    const wrap = (inner: AccountKeySource): AccountKeySource => ({
      ...inner,
      standing: () => (waits ? new Promise(() => {}) : Promise.resolve(now)),
      follow: (changed) => {
        tells.add(changed)
        return () => void tells.delete(changed)
      },
      change: async (_, change) => {
        tries.push(change.kind)
        throw new CloudRefused({ kind: "unanswered" })
      },
    })
    const becomes = (next: AccountKeyStanding) =>
      act(async () => {
        now = next
        for (const tell of [...tells]) tell()
      })
    return { wrap, becomes, tries }
  }

  it("ACCOUNTKEY-014 lost-yes: later requests still come up after a yes whose answer was lost", async () => {
    const { wrap, becomes } = told(replaced)
    await shows(replaced, wrap)
    await press("Yes, it was me")
    await becomes(onlyMe)
    expect(dialog()).toBeNull()
    await becomes({ ...onlyMe, requests: [air] })
    expect(dialog()?.textContent).toContain("Approve MacBook Air?")
  })

  it("ACCOUNTKEY-014 lost-approval: takes the place of an approval, and never sends that one again", async () => {
    const { wrap, becomes, tries } = told({ ...onlyMe, requests: [air] })
    await shows(replaced, wrap)
    await press("Approve")
    expect(button("Try again")).toBeDefined()
    await becomes(replaced)
    expect(dialogs()).toBe(1)
    expect(dialog()?.textContent).toContain("Did you replace your key?")
    expect(document.querySelector('[role="alert"]')).toBeNull()
    await rest()
    expect(button("Yes, it was me")?.disabled).toBe(false)
    expect(button("Try again")).toBeUndefined()
    await press("Yes, it was me")
    expect(tries).toEqual(["approve", "accept_replaced"])
    waits = true
    await closes()
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-014 lost-approval: also ends one that was opened from the row", async () => {
    const { wrap, becomes } = told({ ...onlyMe, requests: [air] })
    await shows(replaced, wrap)
    await closes()
    await press("Review…")
    await rest()
    await press("Approve")
    await becomes(replaced)
    expect(dialogs()).toBe(1)
    expect(said()).not.toContain("Approve MacBook Air?")
  })

  it("ACCOUNTKEY-014 lost-take-back: a code whose answer was lost is never sent for a newer key", async () => {
    let answer = () => {}
    const { wrap, becomes } = told(replaced)
    await shows(replaced, (inner) => ({
      ...wrap(inner),
      change: () =>
        new Promise((_, refuse) => {
          answer = () => refuse(new CloudRefused({ kind: "unanswered" }))
        }),
    }))
    await press("No, take it back")
    await type(sampleRecoveryCode)
    await press("Take it back")
    await becomes(onlyMe)
    expect(dialog()).toBeNull()
    await act(async () => answer())
    await becomes({ kind: "replaced", version: 3 })
    await rest()
    expect(button("Yes, it was me")).toBeDefined()
    expect(button("Try again")).toBeUndefined()
  })

  it("ACCOUNTKEY-014 one-at-a-time: a newer key never opens a second question over the row's", async () => {
    const { wrap, becomes } = told(replaced)
    await shows(replaced, wrap)
    await closes()
    await press("Check…")
    let most = 0
    const watching = new MutationObserver(() => (most = Math.max(most, dialogs())))
    watching.observe(document.body, { childList: true, subtree: true })
    await becomes({ kind: "replaced", version: 3 })
    await rest()
    watching.disconnect()
    expect(most).toBeLessThanOrEqual(1)
    expect(dialogs()).toBe(1)
    await closes()
    expect(dialog()).toBeNull()
  })
})

describe("the person's computers", () => {
  const other = (deviceId: string, name: string): KeyDevice => ({
    deviceId,
    name,
    kind: "computer",
    here: false,
    opens: true,
    signedIn: true,
  })
  const others = [other("mini", "Mac mini"), other("old", "Old laptop")].map((each) => ({
    ...each,
    signedIn: false,
  }))
  const names = () =>
    [...document.querySelectorAll("[data-account-key-computer]")].map((each) =>
      each.getAttribute("data-account-key-computer"),
    )
  const same = (source: AccountKeySource) => source
  const pressRemove = async (name: string) => {
    const found = document.querySelector<HTMLElement>(`[aria-label="Remove ${name}"]`)
    if (!found) throw new Error(`Nothing removes ${name}`)
    await act(async () => found.click())
  }

  it("ACCOUNTKEY-016 every-computer: lists them all, and offers to remove the others only", async () => {
    await shows(onlyMe, same, others)
    await press("See all…")
    expect(names()).toEqual(["here", "mini", "old"])
    expect(document.querySelectorAll('[aria-label^="Remove "]')).toHaveLength(2)
    await press("Done")
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-016 with-the-code: removes the named one after a wrong code, and goes back to the list", async () => {
    const { sent } = await shows(onlyMe, same, others)
    await press("See all…")
    await pressRemove("Old laptop")
    expect(said()).toContain("Remove Old laptop?")
    expect(said()).toContain("keeps what it already has")
    expect(button("Remove")?.disabled).toBe(true)
    await type("nope")
    await press("Remove")
    expect(said()).toContain("That code doesn’t fit")
    expect(sent).toHaveLength(1)
    await type(sampleRecoveryCode)
    await press("Remove")
    expect(names()).toEqual(["here", "mini"])
    expect(sent.at(-1)?.change).toEqual({
      kind: "remove_device",
      deviceId: "old",
      code: sampleRecoveryCode,
    })
    await pressRemove("Mac mini")
    expect(dialog()?.querySelector("input")?.value).toBe("")
  })

  it("ACCOUNTKEY-016 same-name: shows and removes the right one of two with the same name", async () => {
    const twins = [other("one-a1b2", "Mac mini"), other("two-c3d4", "Mac mini")]
    const { sent } = await shows(onlyMe, same, twins)
    await press("See all…")
    const rows = [...document.querySelectorAll("[data-account-key-computer]")]
    expect(rows.map((each) => each.textContent)).toEqual([
      "MacBook ProThis computer",
      "Mac mini (a1b2)ComputerRemove…",
      "Mac mini (c3d4)ComputerRemove…",
    ])
    await pressRemove("Mac mini (c3d4)")
    expect(dialog()?.textContent).toContain("Remove Mac mini (c3d4)?")
    await type(sampleRecoveryCode)
    await press("Remove")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "remove_device", deviceId: "two-c3d4", code: sampleRecoveryCode },
    ])
  })

  it("ACCOUNTKEY-018 without-the-key: shows what a device is, and signs one without the key out with no code", async () => {
    const phone = { ...other("phone", "Pixel"), kind: "phone", opens: false } as const
    const web = { ...other("web", "Firefox"), kind: "browser", opens: false } as const
    const gone = { ...other("gone", "Old laptop"), signedIn: false }
    const plain = { ...other("plain", "Mac mini"), opens: false }
    const { sent } = await shows(onlyMe, same, [phone, web, gone, plain])
    await press("See all…")
    const rows = [...document.querySelectorAll("[data-account-key-computer]")]
    expect(rows.map((each) => each.textContent)).toEqual([
      "MacBook ProThis computer",
      "PixelPhone · Can’t open synced artifactsRemove…",
      "FirefoxBrowser · Can’t open synced artifactsRemove…",
      "Old laptopComputer · Signed outRemove…",
      "Mac miniComputer · Can’t open synced artifactsRemove…",
    ])
    await pressRemove("Pixel")
    expect(said()).toContain("signed out of your account at once")
    expect(dialog()?.querySelector("input")).toBeNull()
    await rest()
    await press("Remove")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "sign_out_device", deviceId: "phone" },
    ])
    expect(names()).toEqual(["here", "web", "gone", "plain"])
  })

  it("ACCOUNTKEY-018 still-signed-in: says that the key is gone and asks to sign out too", async () => {
    const { sent } = await shows(onlyMe, same, [other("mini", "Mac mini")])
    await press("See all…")
    await pressRemove("Mac mini")
    await type(sampleRecoveryCode)
    await press("Remove")
    expect(said()).toContain("Sign Mac mini out too?")
    expect(said()).toContain("can’t open your synced artifacts any more")
    expect(dialog()?.querySelector("input")).toBeNull()
    await rest()
    await press("Sign out")
    expect(sent.map(({ change }) => change.kind)).toEqual([
      "remove_device",
      "sign_out_device",
    ])
    expect(names()).toEqual(["here"])
  })

  it("ACCOUNTKEY-018 a-second-press-is-not-the-answer: a double press on Remove… signs nothing out", async () => {
    const phone = { ...other("phone", "Pixel"), kind: "phone", opens: false } as const
    const { sent } = await shows(onlyMe, same, [phone])
    await press("See all…")
    await pressRemove("Pixel")
    expect(button("Remove")?.disabled).toBe(true)
    await act(async () => button("Remove")?.click())
    expect(sent).toEqual([])
    await rest()
    expect(button("Remove")?.disabled).toBe(false)
  })

  it("ACCOUNTKEY-018 this-computer-without-the-key: lists the devices and signs one out", async () => {
    const { opens: _, ...phone } = other("phone", "Pixel")
    const { sent } = await shows(locked, (source) => ({
      ...source,
      devices: async () => [phone],
    }))
    await press("See all…")
    expect(document.querySelector("[data-account-key-computer]")?.textContent).toBe(
      "PixelComputerRemove…",
    )
    await pressRemove("Pixel")
    expect(dialog()?.querySelector("input")).toBeNull()
    await rest()
    await press("Remove")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "sign_out_device", deviceId: "phone" },
    ])
  })

  it("ACCOUNTKEY-016 lost-removal: a lost answer is sent again under the same id, for the same computer", async () => {
    let lost = true
    const answers: string[] = []
    const { sent } = await shows(
      onlyMe,
      (source) => ({
        ...source,
        devices: async () => {
          if (lost) return [other("mini", "Mac mini"), other("old", "Old laptop")]
          return source.devices()
        },
        change: async (id, change) => {
          await source.change(id, change)
          if (lost) throw new CloudRefused({ kind: "unanswered" })
          answers.push(id)
        },
      }),
      others,
    )
    await press("See all…")
    await pressRemove("Old laptop")
    await type(sampleRecoveryCode)
    await press("Remove")
    expect(button("Remove")).toBeUndefined()
    expect(dialog()?.querySelector("input")?.disabled).toBe(true)
    lost = false
    await press("Try again")
    expect(names()).toEqual(["here", "mini"])
    expect(sent).toHaveLength(2)
    expect(sent[1]).toEqual(sent[0])
    expect(answers).toEqual([sent[0]?.id])
  })

  it("ACCOUNTKEY-016 failed-read: says so, reads again, and closes once this computer lost the key", async () => {
    let refusal: "offline" | "changed_since" | undefined = "offline"
    const { inner } = await shows(
      onlyMe,
      (source) => ({
        ...source,
        devices: async () => {
          if (refusal) throw new CloudRefused({ kind: refusal })
          return source.devices()
        },
      }),
      others,
    )
    await press("See all…")
    expect(dialog()?.textContent).toContain("You’re offline.")
    refusal = undefined
    await press("Try again")
    expect(names()).toEqual(["here", "mini", "old"])
    refusal = "offline"
    await act(async () => inner.change("one", { kind: "stop_servers" }))
    expect(names()).toEqual(["here", "mini", "old"])
    expect(dialog()?.textContent).toContain("You’re offline.")
    refusal = "changed_since"
    await press("Try again")
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-016 removed-elsewhere: a computer that left the list can't be removed here any more", async () => {
    const { inner } = await shows(onlyMe, same, others)
    await press("See all…")
    await pressRemove("Old laptop")
    await act(async () =>
      inner.change("elsewhere", {
        kind: "remove_device",
        deviceId: "old",
        code: sampleRecoveryCode,
      }),
    )
    expect(names()).toEqual(["here", "mini"])
  })

  it("ACCOUNTKEY-016 failed-yes: Not me after a yes that may count points to the list", async () => {
    let now: AccountKeyStanding = { ...onlyMe, requests: [air] }
    await shows(now, (source) => ({
      ...source,
      standing: async () => now,
      change: async () => {
        now = onlyMe
        throw new CloudRefused({ kind: "recovery_code_needed" })
      },
    }))
    await press("Not me")
    expect(said()).toContain("MacBook Air may already be in.")
    expect(button("Approve")).toBeUndefined()
    await press("Close")
    expect(dialog()).toBeNull()
  })
})

describe("a new recovery code", () => {
  const waits: AccountKeyStanding = { ...onlyMe, codeWaits: true }

  it("ACCOUNTKEY-015 with-the-old-one: says that the old one still counts, and switches with it", async () => {
    const { sent } = await shows(waits)
    expect(said()).toContain("Nessa Cloud still uses your old one")
    await press("Switch…")
    await type("WRONG")
    await press("Switch")
    expect(said()).toContain("That’s not your old recovery code")
    await type(sampleRecoveryCode)
    await press("Switch")
    expect(sent.at(-1)?.change).toEqual({
      kind: "replace_code",
      old: { typed: sampleRecoveryCode },
    })
    expect(dialog()).toBeNull()
    expect(said()).not.toContain("Your new recovery code")
  })

  it("ACCOUNTKEY-015 lost-the-old-one: says what the other devices will do before anything is sent", async () => {
    const { sent } = await shows(waits)
    await press("Switch…")
    await press("I lost it")
    expect(said()).toContain("ask if this was you")
    expect(sent).toEqual([])
    await press("Switch without it")
    expect(sent.map(({ change }) => change)).toEqual([
      { kind: "replace_code", old: "lost" },
    ])
    expect(dialog()).toBeNull()
  })

  it("ACCOUNTKEY-015 after-a-new-code: Security shows it as soon as the code is kept", async () => {
    vault.codeSetAt = 1
    const world = standInWorld()
    const inner = inMemoryAccountKey(onlyMe, world.ports)
    const accountKey: AccountKeySource = {
      ...inner,
      standing: async () => (vault.codeSetAt === 1 ? onlyMe : waits),
    }
    const inSecurity = (vaultHere: boolean) =>
      act(async () =>
        root.render(
          <VaultProvider dialog={VaultDialog} source={vault}>
            <CloudProvider
              sources={{ accountKey, vaultHere: () => vaultHere }}
              newId={() => "id"}
            >
              <SecurityTab />
            </CloudProvider>
          </VaultProvider>,
        ),
      )
    await inSecurity(true)
    expect(said()).not.toContain("Your new recovery code")
    await press("Make a new code")
    await press("I’ve saved it")
    await type(pretendCode)
    await press("Confirm")
    await rest()
    expect(said()).toContain("Nessa Cloud still uses your old one")
    await inSecurity(false)
    expect(said()).not.toContain("Your new recovery code")
  })

  it("ACCOUNTKEY-015 locked-half-way: keeps the dialog and the typed code when the vault locks", async () => {
    let isLocked = false
    let tell = () => {}
    const { sent } = await shows(waits, (inner) => ({
      ...inner,
      standing: async () => {
        if (isLocked) throw new CloudRefused({ kind: "locked" })
        return inner.standing()
      },
      follow: (changed) => {
        const before = tell
        tell = () => {
          before()
          changed()
        }
        return inner.follow(changed)
      },
    }))
    await press("Switch…")
    await type(sampleRecoveryCode)
    isLocked = true
    await act(async () => tell())
    expect(document.querySelector<HTMLInputElement>('[role="dialog"] input')?.value).toBe(
      sampleRecoveryCode,
    )
    isLocked = false
    await press("Switch")
    expect(sent).toHaveLength(1)
    expect(dialog()).toBeNull()
  })
})
