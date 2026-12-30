// @vitest-environment jsdom
import { act, useContext, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { AgentView } from "../../../conversation"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import { keysOfChat } from "../model/chat-keys"
import type { SavedSecret, SecretsGateway } from "../model/named-secrets"
import { ChatKeysView } from "./chat-keys-view"
import { AsksInKeys, KeyAskView } from "./key-ask-view"
import { SecretsContext, SecretsProvider, useChatKeys } from "./secrets-context"

const unlock = vi.hoisted(() => vi.fn(async () => true))
vi.mock("../../../vault", () => ({
  useVaultUnlock: () => unlock,
  useVaultSettled: () => 0,
}))

const NAME = "STRIPE_SECRET_KEY"
const KEY = `sk_test_${"M4deUp0nly7Key".repeat(3)}`
const ask = {
  viewId: "0123456789abcdef0123456789abcdef",
  version: "1.0",
  state: "open",
  kind: "key",
  key: { name: NAME, service: "Stripe", why: "to take payments" },
  actions: [
    { id: "ready", label: "It is ready", answer: "Ready." },
    { id: "not_now", label: "Not now", answer: "Not now." },
  ],
  fallback: `This chat needs ${NAME}.`,
} as const satisfies AgentView
const mine: SavedSecret = { name: NAME, lastFour: "4242", keptIn: "vault" }
const other: SavedSecret = { name: "RESEND_API_KEY", lastFour: "a81c", keptIn: "vault" }

let root: Root
let place: HTMLElement
const answered = vi.fn()

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  answered.mockReset()
  unlock.mockReset().mockResolvedValue(true)
  place = document.body.appendChild(document.createElement("div"))
  root = createRoot(place)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

function Page({ views }: { views: readonly AgentView[] }) {
  const gateway = useContext(SecretsContext)
  const known = useChatKeys("chat")
  const [adding, setAdding] = useState(false)
  const keys = keysOfChat(known.saved, views)
  return gateway ? (
    <ChatKeysView
      gateway={gateway}
      sessionId="chat"
      known={known}
      keys={keys}
      adding={adding}
      onAdding={setAdding}
    >
      {keys.asked.map(({ viewId }) => (
        <p key={viewId}>{NAME}</p>
      ))}
    </ChatKeysView>
  ) : null
}

const gatewayOf = (
  items: readonly SavedSecret[],
  changed: Partial<SecretsGateway> = {},
): SecretsGateway => ({ ...sampleSecretsGateway(items), ...changed })

const showAsk = async (
  gateway: SecretsGateway,
  view: typeof ask = ask,
  isHere = true,
) => {
  await act(async () =>
    root.render(
      <SecretsProvider value={gateway}>
        <KeyAskView
          view={view}
          sessionId="chat"
          isHere={isHere}
          disabled={false}
          onAnswer={answered}
        />
      </SecretsProvider>,
    ),
  )
  if (isHere)
    await vi.waitFor(() => expect(place.querySelector(".give-key")).not.toBeNull())
}
const showPage = (gateway: SecretsGateway, views: readonly AgentView[] = []) =>
  act(async () =>
    root.render(
      <SecretsProvider value={gateway}>
        <Page views={views} />
      </SecretsProvider>,
    ),
  )

const button = (words: string, within: ParentNode = place) =>
  [...within.querySelectorAll("button")].find(
    (each) => each.textContent === words || each.getAttribute("aria-label") === words,
  )
const press = (words: string) =>
  act(async () => {
    const at = button(words)
    if (!at) throw new Error(`No button ${words}`)
    at.click()
  })
const field = (label: string) =>
  place.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)
const fill = (label: string, value: string) =>
  act(async () => {
    const at = field(label)
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      at,
      value,
    )
    at?.dispatchEvent(new Event("input", { bubbles: true }))
  })
const menu = async (name: string, item: string) => {
  const trigger = button(`More for ${name}`)
  await act(async () => {
    trigger?.focus()
    trigger?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  const at = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    ({ textContent }) => textContent === item,
  )
  if (!at) throw new Error(`No item ${item}`)
  await act(async () => at.click())
}
const row = (name: string) =>
  place.querySelector<HTMLElement>(`[data-chat-key="${name}"]`)

it("[CHATSECRET-003|test|kept-then-answered] keeps the key for this chat, then answers", async () => {
  const gateway = gatewayOf([])
  const keep = vi.spyOn(gateway, "keep")
  await showAsk(gateway)
  await fill(`Key for ${NAME}`, KEY)
  await press("Use in this chat")
  expect(keep).toHaveBeenCalledExactlyOnceWith(
    { name: NAME, value: KEY, service: "Stripe" },
    "memory",
    "chat",
  )
  expect(answered).toHaveBeenCalledExactlyOnceWith("ready")
  expect(unlock).not.toHaveBeenCalled()
  expect(document.body.innerHTML).not.toContain(KEY)
})

it("[CHATSECRET-003|test|saved-in-vault] opens the vault first, and sends nothing when it stays closed", async () => {
  const gateway = gatewayOf([])
  const keep = vi.spyOn(gateway, "keep")
  await showAsk(gateway)
  await fill(`Key for ${NAME}`, KEY)
  unlock.mockResolvedValue(false)
  await press("Save to vault")
  expect(keep).not.toHaveBeenCalled()
  expect(field(`Key for ${NAME}`)?.value).toBe(KEY)
  unlock.mockResolvedValue(true)
  await press("Save to vault")
  expect(keep.mock.calls[0]?.[1]).toBe("vault")
  expect(answered).toHaveBeenCalledExactlyOnceWith("ready")
})

it("[CHATSECRET-003|test|refused] says why, keeps what was typed and sends nothing", async () => {
  await showAsk(
    gatewayOf([], { keep: async () => ({ ok: false, why: "audit_unavailable" }) }),
  )
  await fill(`Key for ${NAME}`, KEY)
  await press("Use in this chat")
  expect(place.querySelector('[role="alert"]')?.textContent).not.toBe("")
  expect(field(`Key for ${NAME}`)?.value).toBe(KEY)
  expect(answered).not.toHaveBeenCalled()
})

it("asks for the whole key before it keeps anything", async () => {
  const gateway = gatewayOf([])
  const keep = vi.spyOn(gateway, "keep")
  await showAsk(gateway)
  await press("Save to vault")
  expect(place.textContent).toContain("Paste the whole key.")
  expect(document.activeElement).toBe(field(`Key for ${NAME}`))
  expect(keep).not.toHaveBeenCalled()
})

it("[CHATSECRET-003|test|saved-already] gives a saved one with one press", async () => {
  await showAsk(gatewayOf([mine]))
  expect(place.querySelector("input")).toBeNull()
  await press("Use this key")
  expect(answered).toHaveBeenCalledExactlyOnceWith("ready")
})

it("tells the agent about a key it was given but never told of", async () => {
  await showAsk(gatewayOf([{ ...mine, inSession: true }]))
  expect(button("Not now")).toBeUndefined()
  await press("Tell the agent")
  expect(answered).toHaveBeenCalledExactlyOnceWith("ready")
})

it("answers Not now without keeping anything", async () => {
  await showAsk(gatewayOf([]))
  await press("Not now")
  expect(answered).toHaveBeenCalledExactlyOnceWith("not_now")
})

it("[CHATSECRET-007|test|elsewhere] has no field where the chat is not on this computer", async () => {
  await showAsk(gatewayOf([]), ask, false)
  expect(place.textContent).toContain(NAME)
  expect(place.querySelector("input, button")).toBeNull()
})

it("[CHATSECRET-005|test|in-order] shows what is asked for, what the chat has, then the others", async () => {
  const has = { ...other, name: "OPENAI_API_KEY", inSession: true }
  await showPage(gatewayOf([other, has]), [ask])
  expect([...place.querySelectorAll("h3")].map((at) => at.textContent)).toEqual([
    "Asked for",
    "This chat can use",
    "Your other keys",
  ])
})

it("[CHATSECRET-005|test|gives-and-takes-back] gives one to the chat and takes it back", async () => {
  await showPage(gatewayOf([other]))
  await press(`Use ${other.name} in this chat`)
  expect(row(other.name)?.dataset.given).toBe("true")
  await menu(other.name, "Take back")
  expect(row(other.name)?.dataset.given).toBeUndefined()
})

it("[CHATSECRET-005|test|changes-one] puts another value under the name", async () => {
  await showPage(gatewayOf([other]))
  await menu(other.name, "Change key…")
  await vi.waitFor(() =>
    expect(document.activeElement).toBe(field(`Key for ${other.name}`)),
  )
  await fill(`Key for ${other.name}`, `${KEY}zz99`)
  await press("Change")
  expect(row(other.name)?.textContent).toContain("zz99")
  expect(place.querySelector("form")).toBeNull()
  expect(document.body.innerHTML).not.toContain(KEY)
})

it("[CHATSECRET-005|test|adds-one] adds a new one from the empty page", async () => {
  await showPage(gatewayOf([]))
  expect(place.textContent).toContain("No keys")
  await press("Add a key")
  await fill("Name for the key", "database url")
  await fill("Key", KEY)
  await press("Use in this chat")
  expect(row("DATABASE_URL")?.dataset.given).toBe("true")
})

it("[CHATSECRET-005|test|refused] says why at the key it was about", async () => {
  await showPage(
    gatewayOf([other, mine], {
      lend: async () => ({ ok: false, why: "audit_unavailable" }),
    }),
  )
  await press(`Use ${other.name} in this chat`)
  expect(row(other.name)?.querySelector('[role="alert"]')).not.toBeNull()
  expect(row(NAME)?.querySelector('[role="alert"]')).toBeNull()
})

it("[CHATSECRET-005|test|cannot-read] says that the keys can't be shown, and tries again", async () => {
  const gateway = gatewayOf([other])
  const answers = vi
    .spyOn(gateway, "list")
    .mockResolvedValueOnce({ ok: false, why: "unanswered" })
  await showPage(gateway)
  expect(place.textContent).toContain("Can’t show the keys")
  await press("Try again")
  expect(answers).toHaveBeenCalledTimes(2)
  expect(row(other.name)).not.toBeNull()
})

it("[CHATSECRET-005|test|cannot-read] calls no list empty that it could not read again", async () => {
  const gateway = gatewayOf([])
  await showPage(gateway)
  expect(place.textContent).toContain("No keys")
  vi.spyOn(gateway, "list").mockResolvedValueOnce({ ok: false, why: "unanswered" })
  await act(async () =>
    root.render(<SecretsProvider value={gateway}>{null}</SecretsProvider>),
  )
  await showPage(gateway)
  expect(place.textContent).toContain("Can’t show the keys")
  expect(place.textContent).not.toContain("No keys")
  await press("Try again")
  expect(place.textContent).toContain("No keys")
})

it("[CHATSECRET-005|test|vault-locked] says that some may be missing, not that there are none", async () => {
  await showPage(
    gatewayOf([], {
      list: async () => ({ ok: true, value: { items: [], vaultLocked: true } }),
    }),
  )
  expect(place.textContent).not.toContain("No keys")
  await press("Unlock")
  expect(unlock).toHaveBeenCalledOnce()
})

it("[CHATSECRET-003|test|gone-meanwhile] tells nothing about a key that is gone, and takes one instead", async () => {
  const has: SavedSecret = { ...mine, inSession: true }
  const gateway = gatewayOf([])
  const list = vi.spyOn(gateway, "list").mockResolvedValue({
    ok: true,
    value: { items: [has], vaultLocked: false },
  })
  await showAsk(gateway)
  list.mockResolvedValue({ ok: true, value: { items: [], vaultLocked: false } })
  await press("Tell the agent")
  expect(answered).not.toHaveBeenCalled()
  expect(field(`Key for ${NAME}`)).not.toBeNull()
})

it("[CHATSECRET-003|test|deleted-meanwhile] has a field again when the saved one was deleted", async () => {
  const gateway = gatewayOf([])
  const list = vi.spyOn(gateway, "list").mockResolvedValue({
    ok: true,
    value: { items: [mine], vaultLocked: false },
  })
  await showAsk(gateway)
  list.mockResolvedValue({ ok: true, value: { items: [], vaultLocked: false } })
  await press("Use this key")
  expect(answered).not.toHaveBeenCalled()
  expect(field(`Key for ${NAME}`)).not.toBeNull()
})

it("[CHATSECRET-003|test|asked-again] reads the keys again when another ask appears", async () => {
  const gateway = gatewayOf([])
  const list = vi.spyOn(gateway, "list")
  await showAsk(gateway)
  const before = list.mock.calls.length
  await showAsk(gateway, { ...ask, viewId: "f".repeat(32) } as unknown as typeof ask)
  expect(list.mock.calls.length).toBeGreaterThan(before)
})

it("[CHATSECRET-003|test|name-taken] keeps what was typed and offers the one that is saved", async () => {
  const gateway = gatewayOf([])
  await showAsk(gateway)
  await fill(`Key for ${NAME}`, KEY)
  vi.spyOn(gateway, "list").mockResolvedValue({
    ok: true,
    value: { items: [mine], vaultLocked: false },
  })
  vi.spyOn(gateway, "keep").mockResolvedValue({ ok: false, why: "secret_name_taken" })
  vi.spyOn(gateway, "lend").mockResolvedValue({
    ok: true,
    value: { items: [{ ...mine, inSession: true }], vaultLocked: false },
  })
  await press("Use in this chat")
  expect(field(`Key for ${NAME}`)?.value).toBe(KEY)
  await press("Use the one that ends in 4242")
  expect(answered).toHaveBeenCalledExactlyOnceWith("ready")
})

it("is one line while the page beside the chat has its field", async () => {
  await act(async () =>
    root.render(
      <SecretsProvider value={gatewayOf([])}>
        <AsksInKeys value={new Set([ask.viewId])}>
          <KeyAskView
            view={ask}
            sessionId="chat"
            isHere
            disabled={false}
            onAnswer={answered}
          />
        </AsksInKeys>
      </SecretsProvider>,
    ),
  )
  expect(place.textContent).toContain("Asked for in Keys")
  expect(place.querySelector("input, button")).toBeNull()
})

it("[CHATSECRET-005|test|answer-lost] shows how it stands after an answer that was lost", async () => {
  const gateway = gatewayOf([{ ...other, inSession: true }])
  const revoke = gateway.revoke
  gateway.revoke = async (name, sessionId) => {
    await revoke(name, sessionId)
    return { ok: false, why: "unanswered" }
  }
  await showPage(gateway)
  await menu(other.name, "Take back")
  expect(row(other.name)?.dataset.given).toBeUndefined()
  expect(row(other.name)?.querySelector('[role="alert"]')).not.toBeNull()
})

it("[CHATSECRET-003|test|still-typed] keeps what was typed when the saved one can't be used either", async () => {
  const gateway = gatewayOf([])
  await showAsk(gateway)
  await fill(`Key for ${NAME}`, KEY)
  vi.spyOn(gateway, "list").mockResolvedValue({
    ok: true,
    value: { items: [mine], vaultLocked: false },
  })
  vi.spyOn(gateway, "keep").mockResolvedValue({ ok: false, why: "audit_unavailable" })
  vi.spyOn(gateway, "lend").mockResolvedValue({ ok: false, why: "audit_unavailable" })
  await press("Save to vault")
  expect(field(`Key for ${NAME}`)?.value).toBe(KEY)
  await press("Use the one that ends in 4242")
  expect(field(`Key for ${NAME}`)?.value).toBe(KEY)
  expect(answered).not.toHaveBeenCalled()
})

it("asks once for the keys of a chat that several places show", async () => {
  const gateway = gatewayOf([mine])
  const list = vi.spyOn(gateway, "list")
  await act(async () =>
    root.render(
      <SecretsProvider value={gateway}>
        <Page views={[]} />
        <Page views={[]} />
        <KeyAskView
          view={ask}
          sessionId="chat"
          isHere
          disabled={false}
          onAnswer={answered}
        />
      </SecretsProvider>,
    ),
  )
  expect(list).toHaveBeenCalledOnce()
})
