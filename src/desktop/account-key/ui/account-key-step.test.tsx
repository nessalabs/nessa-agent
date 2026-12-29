// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  CloudProvider,
  CloudRefused,
  type AccountKeyChange,
  type AccountKeySource,
  type AccountKeyStanding,
  type CloudRefusal,
} from "../../cloud"
import {
  inMemoryAccountKey,
  sampleRecoveryCode,
} from "../../cloud/adapters/in-memory/in-memory-account-key"
import { standInWorld } from "../../cloud/testing/stand-in-world"
import { VaultProvider } from "../../../vault"
import { PretendVault, pretendCode } from "../../../vault/testing/pretend-vault"
import { VaultDialog } from "../../../vault/ui/dialog"
import type { AccountKeyStepEnd } from ".."
import { AccountKeyStep } from "./account-key-step"

let host: HTMLElement
let root: Root
let vault: PretendVault
beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vault = new PretendVault("7391", 1)
  vault.state = "unlocked"
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
})

const none: AccountKeyStanding = { kind: "none" }
const settle = () => act(async () => new Promise((done) => setTimeout(done)))

async function starts(
  seed: AccountKeyStanding,
  wrap: (source: AccountKeySource) => AccountKeySource = (source) => source,
  vaultHere = true,
  understands = true,
) {
  const inner = inMemoryAccountKey(
    seed,
    standInWorld().ports,
    () => vault.codeSetAt !== undefined,
  )
  const sent: { id: string; change: AccountKeyChange }[] = []
  const wrapped = wrap(inner)
  const sources = {
    vaultHere: () => vaultHere,
    accountKey: {
      ...wrapped,
      change: (id: string, change: AccountKeyChange) => {
        sent.push({ id, change })
        return wrapped.change(id, change)
      },
    },
  }
  const ends: AccountKeyStepEnd[] = []
  let ids = 0
  const newId = () => `id-${++ids}`
  await act(async () =>
    root.render(
      <StrictMode>
        <VaultProvider dialog={VaultDialog} source={vault}>
          <CloudProvider sources={sources} newId={newId}>
            <AccountKeyStep account="me" onEnd={(end) => ends.push(end)} />
          </CloudProvider>
        </VaultProvider>
      </StrictMode>,
    ),
  )
  await settle()
  if (understands && isTelling()) await press("I understand")
  return { inner, sent, ends }
}

const failing =
  (times: number, refusal: CloudRefusal, applied = false) =>
  (source: AccountKeySource): AccountKeySource => {
    let left = times
    return {
      ...source,
      change: async (id, change) => {
        if (left === 0) return source.change(id, change)
        left -= 1
        if (applied) await source.change(id, change)
        throw new CloudRefused(refusal)
      },
    }
  }

const isTelling = () => document.querySelector("[data-account-key-only-you]") !== null
const said = () => document.querySelector('[role="dialog"]')?.textContent ?? ""
const radios = () => [...document.querySelectorAll<HTMLElement>('[role="radio"]')]
const picked = () =>
  radios().find((each) => each.getAttribute("aria-checked") === "true")?.textContent
function radio(name: string) {
  const found = radios().find((each) => each.textContent?.startsWith(name))
  if (!found) throw new Error(`No choice: ${name}`)
  return found
}
async function press(name: string) {
  const found = [...document.querySelectorAll("button")].find(
    (each) => each.textContent === name,
  )
  if (!found || found.disabled) throw new Error(`No button to press: ${name}`)
  await act(async () => found.click())
  await settle()
}
async function type(value: string) {
  const field = document.querySelector<HTMLInputElement>('[role="dialog"] input')
  if (!field) throw new Error("No field")
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      value,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

describe("making the account key before something is kept private", () => {
  it("ACCOUNTKEY-011 has-a-code: makes the key once and asks nothing more", async () => {
    const { inner, sent, ends } = await starts(none)
    expect(sent.map(({ change }) => change)).toEqual([{ kind: "create" }])
    expect(inner.isOpen()).toBe(true)
    expect(said()).toBe("")
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-019 before-the-first-key: says that only the person can open things, and makes no key until they go on", async () => {
    vault.codeSetAt = undefined
    const { sent, ends } = await starts(none, undefined, true, false)
    expect(said()).toContain("Only you can open your things")
    expect(said()).toContain("Even Nessa can’t get them back")
    expect(sent).toEqual([])
    await press("I understand")
    expect(sent.map(({ change }) => change.kind)).toEqual(["create"])
    expect(said()).toContain(pretendCode)
    expect(ends).toEqual([])
  })

  it("ACCOUNTKEY-021 only-me-unless-chosen: starts on Only me, and says who can open things either way", async () => {
    const offered: AccountKeyStanding = { kind: "none", nessaHelps: false }
    const { sent } = await starts(offered, undefined, true, false)
    expect(said()).toContain("Who can open your things?")
    expect(said()).toContain("Even Nessa can’t get them back")
    expect(said()).toContain("Nessa can open them too")
    expect(picked()).toContain("Only me")
    await press("Continue")
    expect(sent.map(({ change }) => change)).toEqual([{ kind: "create" }])
  })

  it("ACCOUNTKEY-021 chosen: makes the key with Nessa’s help, also after keeping a code first", async () => {
    vault.codeSetAt = undefined
    const offered: AccountKeyStanding = { kind: "none", nessaHelps: false }
    const { sent, ends } = await starts(offered, undefined, true, false)
    await act(async () => radio("Me and Nessa").click())
    expect(picked()).toContain("Me and Nessa")
    expect(sent).toEqual([])
    await press("Continue")
    await press("I’ve saved it")
    await type(pretendCode)
    await press("Confirm")
    const asked = { kind: "create", nessaHelps: true }
    expect(sent.map(({ change }) => change)).toEqual([asked, asked])
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-019 not-now: makes no key", async () => {
    const { sent, ends } = await starts(none, undefined, true, false)
    await press("Cancel")
    expect(sent).toEqual([])
    expect(ends).toEqual([{ kind: "cancelled" }])
  })

  it("ACCOUNTKEY-019 key-there-already: says nothing", async () => {
    await starts({ kind: "locked", version: 1, devices: [] }, undefined, true, false)
    expect(isTelling()).toBe(false)
  })

  it("ACCOUNTKEY-020 without-a-code: keeps a recovery code first, then starts over and goes on", async () => {
    vault.codeSetAt = undefined
    const { sent, ends } = await starts({ kind: "locked", version: 1, devices: [] })
    await press("Use recovery code")
    await press("I lost it")
    await act(async () => new Promise((resolve) => setTimeout(resolve, 550)))
    await press("Delete and start over")
    expect(said()).toContain(pretendCode)
    await press("I’ve saved it")
    await type(pretendCode)
    await press("Confirm")
    expect(sent.map(({ change }) => change.kind)).toEqual(["start_over", "start_over"])
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-020 a-key-made-while-saving-the-code: never deletes what the newer key opens without a new yes", async () => {
    vault.codeSetAt = undefined
    let version = 1
    let tell = () => {}
    const { sent, ends } = await starts(
      { kind: "locked", version, devices: [] },
      (source) => ({
        ...source,
        standing: async () => ({ kind: "locked", version, devices: [] }),
        follow: (changed) => {
          tell = changed
          return source.follow(changed)
        },
        change: async (id, change) => {
          await source.change(id, change)
          if (change.kind === "start_over" && change.version !== version)
            throw new CloudRefused({ kind: "changed_since" })
        },
      }),
    )
    await press("Use recovery code")
    await press("I lost it")
    await act(async () => new Promise((resolve) => setTimeout(resolve, 550)))
    await press("Delete and start over")
    version = 2
    await act(async () => tell())
    await settle()
    await press("I’ve saved it")
    await type(pretendCode)
    await press("Confirm")
    const asked = { kind: "start_over", version: 1, understood: true }
    expect(sent.map(({ change }) => change)).toEqual([asked, asked])
    expect(said()).toContain("Delete and start over")
    expect(ends).toEqual([])
  })

  it("ACCOUNTKEY-011 already-here: changes nothing", async () => {
    const { sent, ends } = await starts({
      kind: "open",
      servers: "only_me",
      requests: [],
    })
    expect(sent).toEqual([])
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-012 no-code: keeps the recovery code first, then makes the key", async () => {
    vault.codeSetAt = undefined
    const { inner, ends } = await starts(none)
    expect(said()).toContain(pretendCode)
    expect(inner.isOpen()).toBe(false)
    await press("I’ve saved it")
    await type(pretendCode)
    await press("Confirm")
    expect(inner.isOpen()).toBe(true)
    expect(ends).toEqual([{ kind: "ready" }])
    expect(said()).toBe("")
  })

  it("ACCOUNTKEY-012 code-cancelled: makes no key", async () => {
    vault.codeSetAt = undefined
    const { inner, ends } = await starts(none)
    await press("Cancel")
    expect(ends).toEqual([{ kind: "cancelled" }])
    expect(inner.isOpen()).toBe(false)
  })

  it("ACCOUNTKEY-012 another-computer: never makes a code in this vault for another gateway", async () => {
    const { ends } = await starts(
      none,
      failing(2, { kind: "recovery_code_missing" }),
      false,
    )
    expect(vault.calls).toEqual([])
    expect(said()).toContain("on the computer this account is on")
    await press("Close")
    expect(ends).toEqual([{ kind: "failed", refusal: { kind: "recovery_code_missing" } }])
  })

  it("ACCOUNTKEY-012 one-code: tries again without a second code", async () => {
    vault.codeSetAt = undefined
    const { ends } = await starts(none, failing(2, { kind: "recovery_code_missing" }))
    await press("I’ve saved it")
    await type(pretendCode)
    await press("Confirm")
    expect(said()).not.toContain(pretendCode)
    await press("Try again")
    expect(vault.calls.filter((call) => call.startsWith("confirm"))).toHaveLength(1)
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-012 failed-read: keeps the code dialog while a read fails", async () => {
    vault.codeSetAt = undefined
    let offline = false
    let tell = () => {}
    const { ends } = await starts(none, (source) => ({
      ...source,
      standing: async () => {
        if (offline) throw new CloudRefused({ kind: "unavailable" })
        return source.standing()
      },
      follow: (changed) => {
        tell = changed
        return source.follow(changed)
      },
    }))
    await press("I’ve saved it")
    offline = true
    await act(async () => tell())
    await settle()
    expect(said()).toContain("Check your recovery code")
    offline = false
    await type(pretendCode)
    await press("Confirm")
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 slow-answer: says nothing went wrong while the key is being made", async () => {
    vault.codeSetAt = undefined
    const answers: (() => void)[] = []
    const { ends } = await starts(none, (source) => ({
      ...source,
      change: async (id, change) => {
        await new Promise<void>((done) => answers.push(done))
        return source.change(id, change)
      },
    }))
    const answer = async () => {
      expect(said()).toBe("")
      await act(async () => answers.shift()?.())
      await settle()
    }
    await answer()
    await press("I’ve saved it")
    await type(pretendCode)
    await press("Confirm")
    await answer()
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 reading-again: shows that it tries again until each answer", async () => {
    const reads: ((fails: boolean) => void)[] = []
    const { ends } = await starts(none, (source) => ({
      ...source,
      standing: async () => {
        const fails = await new Promise<boolean>((done) => reads.push(done))
        if (fails) throw new CloudRefused({ kind: "offline" })
        return source.standing()
      },
    }))
    const answers = async (fails: boolean) => {
      await act(async () => reads.splice(0).forEach((done) => done(fails)))
      await settle()
    }
    await answers(true)
    for (const fails of [true, false]) {
      await press("Try again")
      expect(said()).toContain("Trying again…")
      await answers(fails)
    }
    await press("I understand")
    await answers(false)
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 reading-again: keeps trying through the read after a lost answer", async () => {
    let offline = false
    let slow: Promise<void> | undefined = undefined as Promise<void> | undefined
    let arrive = () => {}
    const { ends } = await starts(none, (source) => ({
      ...source,
      standing: async () => {
        if (offline) throw new CloudRefused({ kind: "unanswered" })
        await slow
        return source.standing()
      },
      change: async (id, change) => {
        if (!slow) {
          offline = true
          throw new CloudRefused({ kind: "unanswered" })
        }
        return source.change(id, change)
      },
    }))
    offline = false
    slow = new Promise((done) => (arrive = done))
    await press("Try again")
    expect(said()).toContain("Trying again…")
    await act(async () => arrive())
    await settle()
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 one-press: makes the key with one press after the create and the read both failed", async () => {
    let offline = false
    let recovered = false
    const guard = async <T,>(run: () => Promise<T>) => {
      if (offline) throw new CloudRefused({ kind: "offline" })
      return run()
    }
    const { ends } = await starts(none, (source) => ({
      ...source,
      standing: () => guard(source.standing),
      change: async (id, change) => {
        offline = !recovered
        return guard(() => source.change(id, change))
      },
    }))
    expect(said()).toContain("offline")
    offline = false
    recovered = true
    await press("Try again")
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 focus-returns: gives the keyboard back to what opened it", async () => {
    vault.codeSetAt = undefined
    const opener = document.createElement("button")
    document.body.append(opener)
    opener.focus()
    await starts(none)
    await press("Cancel")
    act(() => root.render(null))
    await settle()
    expect(document.activeElement).toBe(opener)
    opener.remove()
  })

  it("ACCOUNTKEY-011 vault-stays-locked: ends as cancelled and asks nothing", async () => {
    vault.state = "locked"
    const { sent, ends } = await starts(none)
    expect(ends).toEqual([])
    await press("Later")
    expect(ends).toEqual([{ kind: "cancelled" }])
    expect(sent).toEqual([])
  })

  it("ACCOUNTKEY-011 locked-half-way: ends as cancelled when the vault is left locked", async () => {
    vault.codeSetAt = undefined
    const { sent, ends } = await starts(none)
    await press("I’ve saved it")
    await type(pretendCode)
    vault.status = async () => ({
      state: "locked",
      shortPassword: true,
      retryAfterSeconds: 0,
    })
    await press("Confirm")
    expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1)
    await press("Later")
    expect(ends).toEqual([{ kind: "cancelled" }])
    expect(sent).toHaveLength(1)
  })

  it("ACCOUNTKEY-011 vault-opened: goes on once the vault is open", async () => {
    vault.state = "locked"
    const { ends } = await starts(none)
    await type("7391")
    await press("Unlock")
    await press("I understand")
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 key-elsewhere: opens it here instead of making another", async () => {
    const { sent, ends } = await starts({
      kind: "locked",
      version: 1,
      devices: ["MacBook Pro"],
    })
    expect(said()).toContain("Approve this computer on MacBook Pro")
    await press("Use recovery code")
    await type(sampleRecoveryCode)
    await press("Open")
    expect(sent.map(({ change }) => change.kind)).toEqual(["use_recovery_code"])
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 replaced: asks who replaced the key before it goes on", async () => {
    const { sent, ends } = await starts({ kind: "replaced", version: 2 })
    expect(said()).toContain("Did you replace your key?")
    expect(ends).toEqual([])
    await act(async () => new Promise((resolve) => setTimeout(resolve, 550)))
    await press("Yes, it was me")
    expect(sent.map(({ change }) => change.kind)).toEqual(["accept_replaced"])
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 replaced-meanwhile: never takes the lost create for an answer about the key", async () => {
    let now: AccountKeyStanding = none
    const { ends } = await starts(none, (source) => ({
      ...source,
      standing: async () => now,
      change: async () => {
        now = { kind: "replaced", version: 2 }
        throw new CloudRefused({ kind: "unanswered" })
      },
    }))
    expect(said()).toContain("Yes, it was me")
    expect(said()).not.toContain("Try again")
    expect(ends).toEqual([])
  })

  it("ACCOUNTKEY-011 opening-closed: ends as cancelled", async () => {
    const { ends } = await starts({ kind: "locked", version: 1, devices: [] })
    await act(async () =>
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      ),
    )
    expect(ends).toEqual([{ kind: "cancelled" }])
  })

  it("ACCOUNTKEY-011 lost-answer: a key that was made counts, without another press", async () => {
    const { sent, ends } = await starts(none, failing(1, { kind: "unanswered" }, true))
    expect(sent).toHaveLength(1)
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 never-arrived: sends the same id again", async () => {
    const { sent, ends } = await starts(none, failing(1, { kind: "unanswered" }))
    expect(said()).toContain("Nessa Cloud didn’t answer")
    expect(ends).toEqual([])
    await press("Try again")
    expect(sent.map(({ id }) => id)).toEqual([sent[0]?.id, sent[0]?.id])
    expect(ends).toEqual([{ kind: "ready" }])
  })

  it("ACCOUNTKEY-011 refused: says why and ends as failed when closed", async () => {
    const { ends } = await starts(none, failing(1, { kind: "signed_out" }))
    expect(said()).toContain("Sign in again")
    expect(said()).not.toContain("Try again")
    await press("Close")
    expect(ends).toEqual([{ kind: "failed", refusal: { kind: "signed_out" } }])
  })
})
