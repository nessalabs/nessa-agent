// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  CloudProvider,
  CloudRefused,
  CloudSourcesOf,
  type AccountKeyChange,
  type AccountKeySource,
  type AccountKeyStanding,
  type KeyRequest,
} from "../../cloud"
import {
  inMemoryAccountKey,
  sampleNumber,
  sampleRecoveryCode,
} from "../../cloud/adapters/in-memory/in-memory-account-key"
import { standInWorld, testNow } from "../../cloud/testing/stand-in-world"
import { VaultProvider } from "../../../vault"
import { VaultDialog } from "../../../vault/ui/dialog"
import { PretendVault } from "../../../vault/testing/pretend-vault"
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

async function shows(seed: AccountKeyStanding, wrap = (s: AccountKeySource) => s) {
  const world = standInWorld()
  const inner = inMemoryAccountKey(seed, world.ports)
  const sent: { id: string; change: AccountKeyChange }[] = []
  const accountKey = wrap({
    standing: inner.standing,
    follow: inner.follow,
    change: (id, change) => {
      sent.push({ id, change })
      return inner.change(id, change)
    },
  })
  const sources = { accountKey }
  const newId = () => `id-${++ids}`
  await act(async () =>
    root.render(
      <VaultProvider dialog={VaultDialog} source={vault}>
        <CloudProvider sources={sources} newId={newId}>
          <AccountKeyApprovals sources={sources}>
            <WhoCanUnlockRow account="me" />
          </AccountKeyApprovals>
        </CloudProvider>
      </VaultProvider>,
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
const locked: AccountKeyStanding = { kind: "locked", devices: ["MacBook Pro"] }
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
    await shows({ kind: "locked", devices: [] })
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
