import { expect, it, vi } from "vitest"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import type { SecretsGateway } from "../model/named-secrets"
import type { SecretRefusal } from "../model/secret-step"
import { giveKey, type HowToGive } from "./give-key"
import { withKeyNames } from "./key-names"

const ask = { name: "STRIPE_KEY", service: "Stripe" }
const value = "sk_test_made_up_0123456789"
const refuses = (why: SecretRefusal) => async () => ({ ok: false, why }) as const

function desk(changed: Partial<SecretsGateway> = {}, opens = true) {
  const did: string[] = []
  const real = sampleSecretsGateway()
  const seen = <A extends unknown[], R>(name: string, call: (...args: A) => R) => {
    return (...args: A) => {
      did.push(name)
      return call(...args)
    }
  }
  const gateway = {
    ...real,
    list: seen("list", changed.list ?? real.list),
    keep: seen("keep", changed.keep ?? real.keep),
    lend: seen("lend", changed.lend ?? real.lend),
  }
  const ports = {
    gateway,
    sessionId: "chat",
    unlock: seen("unlock", async () => opens),
    tell: seen("tell", () => {}),
  }
  return { did, real, give: (how: HowToGive) => giveKey(ports, ask, how) }
}

it("[CHATSECRET-003|test|told-after-kept] keeps the key first and then tells the agent", async () => {
  const chat = desk()
  expect(await chat.give({ how: "keep", value, keepIn: "memory" })).toBeUndefined()
  expect(chat.did).toEqual(["keep", "tell"])
  const vault = desk()
  await vault.give({ how: "keep", value, keepIn: "vault" })
  expect(vault.did).toEqual(["unlock", "keep", "tell"])
})

it("[CHATSECRET-003|test|a-refusal-sends-nothing] tells the agent nothing when a key was not kept", async () => {
  for (const why of ["unavailable", "unanswered", "audit_unavailable"] as const) {
    const chat = desk({ keep: refuses(why) })
    expect(await chat.give({ how: "keep", value, keepIn: "memory" })).toBe(why)
    expect(chat.did).toEqual(["keep"])
  }
  const closed = desk({}, false)
  expect(await closed.give({ how: "keep", value, keepIn: "vault" })).toBe("closed")
  expect(closed.did).toEqual(["unlock"])
  const taken = desk({ keep: refuses("secret_name_taken") })
  await taken.give({ how: "keep", value, keepIn: "memory" })
  expect(taken.did).toEqual(["keep", "list"])
})

it("[CHATSECRET-003|test|a-locked-vault-is-opened] opens the vault once and tries once more", async () => {
  let locked = true
  const chat = desk({
    lend: async () =>
      locked
        ? ((locked = false), { ok: false, why: "vault_locked" })
        : { ok: true, value: { items: [], vaultLocked: false } },
  })
  expect(await chat.give({ how: "lend" })).toBeUndefined()
  expect(chat.did).toEqual(["lend", "unlock", "lend", "tell"])
  const stays = desk({ lend: refuses("vault_locked") })
  expect(await stays.give({ how: "lend" })).toBe("vault_locked")
  expect(stays.did).toEqual(["lend", "unlock", "lend"])
})

it("[CHATSECRET-005|test|a-chat-hears-every-change] each watched chat follows changes made for another", async () => {
  const gateway = withKeyNames(sampleSecretsGateway())
  const [one, two] = [gateway.chat("one"), gateway.chat("two")]
  const heard = vi.fn()
  one.subscribe(heard)
  two.subscribe(heard)
  const here = (chat: typeof one) =>
    chat.snapshot().saved?.items.map(({ inSession }) => inSession)
  await gateway.keep({ ...ask, value }, "memory", "one")
  await vi.waitFor(() => expect([here(one), here(two)]).toEqual([[true], [false]]))
  await gateway.revoke(ask.name, "one")
  expect(here(one)).toEqual([false])
  await gateway.forget(ask.name)
  await vi.waitFor(() => expect([here(one), here(two)]).toEqual([[], []]))
})

it("[CHATSECRET-005|test|the-newest-answer-stands] a list asked for before a change does not undo it", async () => {
  const real = sampleSecretsGateway()
  let late: () => void = () => {}
  let isLate = true
  const gateway = withKeyNames({
    ...real,
    list: async (sessionId) => {
      const told = await real.list(sessionId)
      if (isLate) await new Promise<void>((go) => (late = go))
      return told
    },
  })
  const chat = gateway.chat("one")
  chat.subscribe(() => {})
  await gateway.keep({ ...ask, value }, "memory", "one")
  isLate = false
  late()
  await Promise.resolve()
  await Promise.resolve()
  expect(chat.snapshot().saved?.items).toHaveLength(1)
})

it("[CHATSECRET-005|test|unread-keeps-the-last] says it could not read and keeps what it had", async () => {
  const real = sampleSecretsGateway([
    { name: "A", lastFour: "1234", keptIn: "vault", inSession: true },
  ])
  let fails = false
  const gateway = withKeyNames({
    ...real,
    list: (sessionId) => (fails ? refuses("unanswered")() : real.list(sessionId)),
  })
  const chat = gateway.chat("one")
  chat.subscribe(() => {})
  await vi.waitFor(() => expect(chat.snapshot().saved?.items).toHaveLength(1))
  fails = true
  await gateway.list("one")
  expect(chat.snapshot()).toMatchObject({ unread: "unanswered", saved: { items: [{}] } })
})
