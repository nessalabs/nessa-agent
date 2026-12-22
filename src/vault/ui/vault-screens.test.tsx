// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { VaultRefusal } from "../application/ports"
import { PretendVault, pretendCode } from "../testing/pretend-vault"
import { VaultPassphraseControl } from "./change-control"
import { VaultRecoveryCodeControl } from "./code-control"
import { VaultProvider, useVaultUnlock } from "./provider"
import { VaultDialog } from "./dialog"

let root: Root
let host: HTMLElement
const opened = vi.fn()

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  opened.mockClear()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
})

function Use() {
  const ensure = useVaultUnlock()
  return <button onClick={() => void ensure().then(opened)}>Use a secret</button>
}
const open = (vault: PretendVault) =>
  act(async () =>
    root.render(
      <VaultProvider dialog={VaultDialog} source={vault}>
        <Use />
        <VaultPassphraseControl />
        <VaultRecoveryCodeControl />
      </VaultProvider>,
    ),
  )
const text = () => document.querySelector('[role="dialog"]')?.textContent ?? ""
const inputs = () => [
  ...document.querySelectorAll<HTMLInputElement>(".vault-dialog input"),
]
function button(name: string) {
  const found = [...document.querySelectorAll("button")].find(
    (item) => item.textContent === name,
  )
  if (!found) throw new Error(`No button ${name} in: ${document.body.textContent}`)
  return found
}
const press = (name: string) => act(async () => button(name).click())
const type = (value: string, index = 0) =>
  act(async () => {
    const input = inputs()[index]
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      value,
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
async function choose(password: string) {
  await type(password, 0)
  await type(password, 1)
}
async function keepCode() {
  expect(text()).toContain(pretendCode)
  await press("I’ve saved it")
  expect(text()).not.toContain(pretendCode)
  await type(pretendCode)
  await press("Confirm")
}

it("[VAULTSCREEN-003|test|short-setup] sets four digits after the code is kept, typed once", async () => {
  const vault = new PretendVault()
  await open(vault)
  await press("Use a secret")
  await choose("4821")
  await press("Create vault")
  await keepCode()
  expect(vault.calls).toEqual([
    "setup 4821",
    "make",
    `confirm ${pretendCode}`,
    "setup 4821",
  ])
  expect(opened).toHaveBeenCalledExactlyOnceWith(true)
  expect(text()).toBe("")
})

it("[VAULTSCREEN-003|test|short-change] changes to four digits after the code is kept", async () => {
  const vault = new PretendVault("a long enough password")
  vault.state = "unlocked"
  await open(vault)
  await press("Change password")
  await choose("4821")
  await act(async () =>
    document
      .querySelector("[data-vault-change] form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
  )
  await keepCode()
  expect(vault.calls).toEqual([
    "change 4821",
    "make",
    `confirm ${pretendCode}`,
    "change 4821",
  ])
  expect(text()).toContain("Your password changed")
})

it("[VAULTSCREEN-003|test|closed-half-way] forgets the password and the code when closed", async () => {
  const vault = new PretendVault()
  await open(vault)
  await press("Use a secret")
  await choose("4821")
  await press("Create vault")
  await press("Cancel")
  expect(opened).toHaveBeenCalledExactlyOnceWith(false)
  expect(vault.calls).toEqual(["setup 4821", "make"])
  await press("Use a secret")
  expect(inputs().map((input) => input.value)).toEqual(["", ""])
  expect(text()).not.toContain(pretendCode)
})

it("[VAULTSCREEN-004|test|minimum-by-computer] asks for 4 with a key store and 15 without", async () => {
  const vault = new PretendVault()
  await open(vault)
  await press("Use a secret")
  expect(text()).toContain("4 digits or more")
  await choose("482")
  expect(button("Create vault").disabled).toBe(true)
  await choose("4821")
  expect(button("Create vault").disabled).toBe(false)
  await press("Later")
  vault.keyStore = false
  await press("Use a secret")
  expect(text()).toContain("15 characters or more")
  await choose("4821")
  expect(button("Create vault").disabled).toBe(true)
  await choose("fifteen letters")
  expect(button("Create vault").disabled).toBe(false)
})

it("[VAULTSCREEN-005|test|wait-counts-down] counts the wait down and then takes a password", async () => {
  vi.useFakeTimers()
  const vault = new PretendVault("4821", 1)
  vault.retryAfterSeconds = 61
  await open(vault)
  await press("Use a secret")
  expect(text()).toContain("Try again in 1:01")
  expect(inputs()[0].disabled).toBe(true)
  await act(async () => vi.advanceTimersByTime(2_000))
  expect(text()).toContain("Try again in 0:59")
  await act(async () => vi.advanceTimersByTime(59_000))
  expect(text()).not.toContain("Try again in")
  expect(text()).not.toContain("Too many")
  expect(document.activeElement).toBe(inputs()[0])
  vault.retryAfterSeconds = 0
  await type("4821")
  await press("Unlock")
  expect(opened).toHaveBeenCalledExactlyOnceWith(true)
})

it("[VAULTSCREEN-005|test|code-during-wait] takes the recovery code during the wait", async () => {
  const vault = new PretendVault("4821", 1)
  vault.retryAfterSeconds = 3600
  await open(vault)
  await press("Use a secret")
  await press("Use recovery code")
  await type(pretendCode)
  await press("Unlock")
  expect(text()).toContain("Set a new password")
})

it("[VAULTSCREEN-006|test|unlock-with-code] opens with the code and sets a new password", async () => {
  const vault = new PretendVault("4821", 1)
  await open(vault)
  await press("Use a secret")
  await press("Use recovery code")
  await type("wrong")
  await press("Unlock")
  expect(document.querySelector('[role="alert"]')?.textContent).toContain("recovery code")
  expect(inputs()[0].value).toBe("wrong")
  await type(pretendCode)
  await press("Unlock")
  expect(opened).not.toHaveBeenCalled()
  await choose("7315")
  await press("Set password")
  expect(vault.password).toBe("7315")
  expect(vault.state).toBe("unlocked")
  expect(opened).toHaveBeenCalledExactlyOnceWith(true)
})

it("[VAULTSCREEN-006|test|key-missing] goes to the code when this computer’s key is gone", async () => {
  const vault = new PretendVault("4821", 1)
  vault.keyLost = true
  await open(vault)
  await press("Use a secret")
  await type("4821")
  await press("Unlock")
  expect(text()).toContain("Enter the recovery code you saved")
  expect(document.querySelector('[role="alert"]')).not.toBeNull()
})

it("[VAULTSCREEN-006|test|new-password-later] leaves the vault open when the new password waits", async () => {
  const vault = new PretendVault("4821", 1)
  await open(vault)
  await press("Use a secret")
  await press("Use recovery code")
  await type(pretendCode)
  await press("Unlock")
  await press("Later")
  expect(opened).toHaveBeenCalledExactlyOnceWith(true)
  expect(vault.password).toBe("4821")
})

it("[VAULTSCREEN-007|test|code-row] says whether a code is set and makes the first one", async () => {
  const vault = new PretendVault("4821")
  vault.state = "unlocked"
  await open(vault)
  expect(host.textContent).toContain("Not set")
  await press("Make a code")
  expect(text()).not.toContain("old code")
  await keepCode()
  expect(text()).toBe("")
  expect(host.textContent).toContain("2026")
  button("Make a new code")
})

it("[VAULTSCREEN-007|test|replaces-code] says the old code stops working", async () => {
  const vault = new PretendVault("4821", 1)
  vault.state = "unlocked"
  await open(vault)
  await press("Make a new code")
  expect(text()).toContain("your old code stops opening this vault")
})

it("[VAULTSCREEN-002|test|lost-confirmation] tells an open vault to keep both codes and a new one to make another", async () => {
  const vault = new PretendVault("4821", 1)
  vault.state = "unlocked"
  const lose = vi.fn(async () => {
    throw new VaultRefusal("vault_recovery_code_not_confirmed")
  })
  vault.confirmRecoveryCode = lose
  await open(vault)
  await press("Make a new code")
  await press("I’ve saved it")
  await type(pretendCode)
  await press("Confirm")
  expect(text()).toContain("Keep this code and any older one")
  expect(text()).not.toContain("Try again")
  await press("Close")
  expect(lose).toHaveBeenCalledOnce()

  const fresh = new PretendVault()
  fresh.confirmRecoveryCode = lose
  await open(fresh)
  await press("Use a secret")
  await choose("4821")
  await press("Create vault")
  await press("I’ve saved it")
  await type(pretendCode)
  await press("Confirm")
  expect(text()).toContain("isn’t in use")
  await press("Try again")
  expect(text()).toContain(pretendCode)
  expect(lose).toHaveBeenCalledTimes(2)
})

it("[VAULTSCREEN-003|test|code-lost-before-setup] starts the code over when the gateway lost it, and stays closable", async () => {
  const vault = new PretendVault()
  await open(vault)
  await press("Use a secret")
  await choose("4821")
  await press("Create vault")
  vault.forgetCode()
  await press("I’ve saved it")
  await type(pretendCode)
  await press("Confirm")
  expect(text()).toContain("Nessa no longer has that code")
  await press("Try again")
  await press("I’ve saved it")
  await type(pretendCode)
  vault.dropAfterConfirm = true
  await press("Confirm")
  expect(text()).toContain("Keep your recovery code")
  expect(text()).toContain(pretendCode)
  await keepCode()
  expect(vault.state).toBe("unlocked")
  expect(opened).toHaveBeenCalledExactlyOnceWith(true)
})

it("[VAULTSCREEN-007|test|set-while-changing] says that the code is set after a change set it", async () => {
  const vault = new PretendVault("a long enough password")
  vault.state = "unlocked"
  await open(vault)
  await press("Change password")
  await choose("4821")
  await act(async () =>
    document
      .querySelector("[data-vault-change] form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
  )
  await keepCode()
  await press("Close")
  expect(host.textContent).not.toContain("Not set")
  button("Make a new code")
})

it("[VAULTSCREEN-007|test|one-code-at-setup] asks for one code when there was no vault yet", async () => {
  const vault = new PretendVault()
  await open(vault)
  await press("Make a code")
  await choose("4821")
  await press("Create vault")
  await keepCode()
  expect(text()).toBe("")
  expect(vault.calls.filter((call) => call === "make")).toHaveLength(1)
})

it("[VAULTSCREEN-005|test|no-fingerprint-during-wait] does not ask for a fingerprint that cannot work yet", async () => {
  const vault = new PretendVault("4821", 1)
  vault.retryAfterSeconds = 60
  const unlock = vi.fn(async () => "unlocked" as const)
  const saved = async () => ({ available: true, saved: true })
  await open(
    Object.assign(vault, { biometrics: { status: saved, unlock, forget: saved } }),
  )
  await press("Use a secret")
  expect(unlock).not.toHaveBeenCalled()
  expect(button("Use recovery code").disabled).toBe(false)
})

it("[VAULTSCREEN-005|test|wait-survives-a-look-at-the-code] keeps counting while the code form is open", async () => {
  vi.useFakeTimers()
  const vault = new PretendVault("4821", 1)
  vault.retryAfterSeconds = 60
  await open(vault)
  await press("Use a secret")
  await act(async () => vi.advanceTimersByTime(10_000))
  await press("Use recovery code")
  await act(async () => vi.advanceTimersByTime(20_000))
  await press("Use password")
  expect(text()).toContain("Try again in 0:30")
  await press("Use recovery code")
  await act(async () => vi.advanceTimersByTime(30_000))
  await press("Use password")
  expect(inputs()[0].disabled).toBe(false)
})

it("[VAULTSCREEN-006|test|new-password-lost] does not call the vault open once a change got no answer", async () => {
  const vault = new PretendVault("4821", 1)
  await open(vault)
  await press("Use a secret")
  await press("Use recovery code")
  await type(pretendCode)
  await press("Unlock")
  const answers = vault.status
  vault.changePassphrase = async () => {
    vault.state = "locked"
    vault.status = async () => {
      throw new VaultRefusal("vault_unavailable")
    }
    throw new VaultRefusal("vault_change_not_confirmed")
  }
  await choose("7315")
  await press("Set password")
  expect(text()).not.toContain("Your vault is open")
  expect(text()).toContain("The change was not confirmed")
  vault.status = answers
  await press("Try again")
  expect(text()).toContain("Enter your password")
  await press("Later")
  expect(opened).toHaveBeenCalledExactlyOnceWith(false)
})

it("[VAULTSCREEN-007|test|password-before-code] asks for a new password first after the code opened the vault", async () => {
  const vault = new PretendVault("4821", 1)
  vault.state = "unlocked"
  vault.makeRecoveryCode = async () => {
    throw new VaultRefusal("vault_password_change_needed")
  }
  await open(vault)
  await press("Make a new code")
  expect(text()).toContain("Set a new password first")
  expect(text()).not.toContain("15")
})
