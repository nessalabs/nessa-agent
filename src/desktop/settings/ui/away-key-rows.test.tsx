// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { VaultProvider } from "../../../vault"
import { vaultAt } from "../../../vault/testing/standing"
import { VaultDialog } from "../../../vault/ui/dialog"
import { awayKeysGateway, type AwayKeysGateway } from "../adapters/away-keys-gateway"
import type { AwayKeysTold } from "../model/away-keys"
import { AwayKeyRows } from "./away-key-rows"
import { RentedMachinesProvider } from "./settings-wiring"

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
})

const told = (saved: boolean): AwayKeysTold => ({
  ok: true,
  keys: [{ agent: "claude", saved }],
})
const fake = (over: Partial<AwayKeysGateway> = {}) => ({
  read: vi.fn(async () => told(false)),
  save: vi.fn(async () => told(true)),
  remove: vi.fn(async () => told(false)),
  ...over,
})
const render = (gateway?: AwayKeysGateway) =>
  act(async () =>
    root.render(
      <VaultProvider source={vaultAt("unlocked")} dialog={VaultDialog}>
        <RentedMachinesProvider awayKeys={gateway}>
          <AwayKeyRows />
        </RentedMachinesProvider>
      </VaultProvider>,
    ),
  )
function must<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("not there")
  return value
}
const row = () => must(host.querySelector<HTMLElement>('[data-setting="away-keys"]'))
const press = (action: string) =>
  act(async () =>
    must(
      host.querySelector<HTMLButtonElement>(`[data-away-key-action="${action}"]`),
    ).click(),
  )
const dialog = () => document.querySelector("[data-away-key-dialog]")
const type = (value: string) =>
  act(async () => {
    const input = must(must(dialog()).querySelector("input"))
    must(Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set).call(
      input,
      value,
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
const submit = () =>
  act(async () => {
    must(must(dialog()).querySelector("form")).dispatchEvent(
      new Event("submit", { bubbles: true, cancelable: true }),
    )
  })

it("saves a key and says only that it is there", async () => {
  const gateway = fake()
  await render(gateway)
  expect(row().dataset.awayKey).toBe("missing")
  await press("add")
  await type("  sk-ant-made-up-0123456789  ")
  await submit()
  expect(gateway.save).toHaveBeenCalledWith("claude", "sk-ant-made-up-0123456789")
  expect(dialog()).toBeNull()
  expect(row().dataset.awayKey).toBe("saved")
  expect(document.body.innerHTML).not.toContain("sk-ant-made-up")
  await press("remove")
  expect(gateway.remove).toHaveBeenCalledWith("claude")
  expect(row().dataset.awayKey).toBe("missing")
})

it("keeps the dialog and the typed key when saving is refused", async () => {
  const gateway = fake({
    save: async () => ({ ok: false, refusal: "invalid_request" }),
  })
  await render(gateway)
  await press("add")
  await type("half")
  await submit()
  const open = must(dialog())
  expect(open.querySelector("input")?.value).toBe("half")
  expect(open.querySelector('[role="alert"]')?.textContent).toContain("whole API key")
  expect(row().dataset.awayKey).toBe("missing")
})

it("keeps the dialog and the typed key when the vault is locked", async () => {
  const gateway = fake({ save: async () => ({ ok: false, refusal: "vault_locked" }) })
  await render(gateway)
  await press("add")
  await type("sk-ant-made-up-0123456789")
  await submit()
  const open = must(dialog())
  expect(open.querySelector("input")?.value).toBe("sk-ant-made-up-0123456789")
  expect(open.querySelector('[role="alert"]')?.textContent).toContain("Nessa is locked")
})

it("reads the keys again when it is unknown whether one was saved", async () => {
  const read = vi.fn(async () => told(false))
  const gateway = fake({
    read,
    save: async () => {
      read.mockResolvedValue(told(true))
      return { ok: false, refusal: "away_key_audit_unavailable" }
    },
  })
  await render(gateway)
  await press("add")
  await type("sk-ant-made-up-0123456789")
  await submit()
  expect(must(dialog()).textContent).toContain("Check whether the key changed")
  expect(row().dataset.awayKey).toBe("saved")
})

it("says why the keys can't be read and reads again", async () => {
  let answer: AwayKeysTold = { ok: false, refusal: "unanswered" }
  await render(fake({ read: async () => answer }))
  expect(row().textContent).toContain("didn’t answer")
  answer = told(true)
  await act(async () => must(row().querySelector("button")).click())
  expect(row().dataset.awayKey).toBe("saved")
})

it("says a locked vault as locked and offers no key", async () => {
  await render(fake({ read: async () => ({ ok: false, refusal: "vault_locked" }) }))
  expect(row().dataset.awayKey).toBe("locked")
  expect(row().querySelector("button")?.textContent).toBe("Unlock")
})

it("reads refusals from the gateway by their code", async () => {
  const refusing = (code: string) =>
    awayKeysGateway(async () => {
      throw new NessaRpcError(code, code)
    }).read()
  expect(await refusing("vault_locked")).toEqual({ ok: false, refusal: "vault_locked" })
  expect(await refusing("something_else")).toEqual({ ok: false, refusal: "unanswered" })
})
