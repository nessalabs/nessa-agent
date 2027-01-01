import { expect, it, vi } from "vitest"
import type { SavedSecrets, SecretsGateway } from "../model/named-secrets"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import { withKeyNames } from "./key-names"
import { SecretStepRun } from "./secret-step-run"

const KEY = `sk-proj-${"aB3dE6gH9jK2mN5pQ8".repeat(2)}`

function chat(draft: string, change: Partial<SecretsGateway> = {}) {
  const now = { draft, sent: [] as string[] }
  const saved: SavedSecrets = {
    items: [{ name: "GROQ_API_KEY", lastFour: "abcd", keptIn: "vault" }],
    vaultLocked: false,
  }
  const gateway = {
    list: vi.fn(async () => ({ ok: true as const, value: saved })),
    keep: vi.fn(async () => ({ ok: true as const, value: saved })),
    lend: vi.fn(async () => ({ ok: true as const, value: saved })),
    ...change,
  }
  const named = withKeyNames({ ...sampleSecretsGateway(), ...gateway })
  const unlock = vi.fn(async () => true)
  const run = new SecretStepRun({
    gateway: named,
    sessionId: "s1",
    unlock,
    draftText: () => now.draft,
    replaceDraft: (text) => {
      now.draft = text
    },
    send: () => {
      now.sent.push(now.draft)
      now.draft = ""
    },
  })
  return { now, gateway, named, unlock, run }
}
const settled = () => new Promise((resolve) => setTimeout(resolve))

it("sends a message with no key in it at once and asks nothing", () => {
  const { now, gateway, run } = chat("hello")
  run.press()
  expect(now.sent).toEqual(["hello"])
  expect(gateway.list).not.toHaveBeenCalled()
})

it("[NAMEDSECRET-005|test|the-message-that-goes] carries the name and never the key", async () => {
  const { now, gateway, unlock, run } = chat(`call it with ${KEY}`)
  run.press()
  expect(now.sent).toEqual([])
  run.tell({ type: "keep", keepIn: "vault" })
  await settled()
  expect(unlock).toHaveBeenCalledOnce()
  expect(gateway.keep).toHaveBeenCalledWith(
    { value: KEY, service: "OpenAI", name: "OPENAI_API_KEY" },
    "vault",
    "s1",
  )
  expect(now.sent).toHaveLength(1)
  expect(now.sent[0]).toContain("call it with $OPENAI_API_KEY")
  expect(now.sent[0]).toContain("run_with_secrets")
  expect(now.sent[0]).not.toContain(KEY)
})

it("[NAMEDSECRET-005|test|refused] keeps the message when the key was not kept", async () => {
  const { now, run } = chat(`use ${KEY}`, {
    keep: async () => ({ ok: false, why: "unavailable" }),
  })
  run.press()
  run.tell({ type: "keep", keepIn: "memory" })
  await settled()
  expect(now).toEqual({ draft: `use ${KEY}`, sent: [] })
  expect(run.snapshot()).toMatchObject({ at: "asking", problem: { why: "unavailable" } })
})

it("sends nothing when the message changed while the key was kept", async () => {
  const { now, run } = chat(`use ${KEY}`)
  run.press()
  run.tell({ type: "keep", keepIn: "memory" })
  now.draft = "never mind"
  await settled()
  expect(now).toEqual({ draft: "never mind", sent: [] })
})

it("[NAMEDSECRET-008|test|a-saved-name] lends a saved key by its name", async () => {
  const { now, gateway, run } = chat("use $GROQ_API_KEY and $HOME")
  run.press()
  await settled()
  expect(gateway.lend).toHaveBeenCalledOnce()
  expect(gateway.lend).toHaveBeenCalledWith("GROQ_API_KEY", "s1")
  expect(now.sent[0]).toMatch(/^use \$GROQ_API_KEY and \$HOME\n\n\$GROQ_API_KEY is a key/)
})

it("[NAMEDSECRET-003|test|moved-on-after-send] sends a message with a saved name also when the person moved on", async () => {
  const { now, run } = chat("use $GROQ_API_KEY")
  run.press()
  run.leave()
  await settled()
  expect(now.sent).toHaveLength(1)
})

it("[NAMEDSECRET-003|test|moved-on-while-asked] sends nothing when the person left the step unanswered", async () => {
  const { now, run } = chat(`use ${KEY}`)
  run.press()
  run.tell({ type: "keep", keepIn: "memory" })
  run.leave()
  await settled()
  expect(now).toEqual({ draft: `use ${KEY}`, sent: [] })
})

it("[NAMEDSECRET-008|test|not-lent] still sends when nothing could be lent", async () => {
  const { now, run } = chat("use $GROQ_API_KEY", {
    list: async () => ({ ok: false, why: "unanswered" }),
  })
  run.press()
  await settled()
  expect(now.sent).toEqual(["use $GROQ_API_KEY"])
})

it("[NAMEDSECRET-013|test|opens-when-typed] opens once for each time it is typed", async () => {
  const { now, run } = chat("")
  const type = (text: string) => {
    now.draft = text
    run.typed(text)
  }
  type("an old @vault")
  expect(run.snapshot().at).toBe("closed")
  type("use ")
  type("use @")
  type("use @vault")
  expect(run.snapshot().at).toBe("picking")
  await settled()
  run.tell({ type: "back" })
  type("use @vault and")
  expect(run.snapshot().at).toBe("closed")
  type("use ")
  type("use @")
  type("use @vault")
  await settled()
  run.tell({ type: "picked", name: "GROQ_API_KEY" })
  expect(now).toEqual({ draft: "use $GROQ_API_KEY ", sent: [] })
})

it("[NAMEDSECRET-015|test|known-keys-at-once] shows what the window knows while it asks again", async () => {
  const two = {
    items: ["GROQ_API_KEY", "NEW_KEY"].map((name) => ({
      name,
      lastFour: "abcd",
      keptIn: "vault" as const,
    })),
    vaultLocked: false,
  }
  const { now, gateway, named, run } = chat("", {
    lend: async () => ({ ok: true, value: two }),
  })
  const type = (text: string) => {
    now.draft = text
    run.typed(text)
  }
  const shown = () => {
    const step = run.snapshot()
    return step.at === "picking" ? step.saved?.map(({ name }) => name) : step.at
  }
  type("")
  type("@")
  expect(shown()).toBeUndefined()
  await settled()
  expect(shown()).toEqual(["GROQ_API_KEY"])
  type("@g")
  type("@gr")
  expect(gateway.list).toHaveBeenCalledTimes(1)
  type("")
  await named.lend("NEW_KEY", "elsewhere")
  type("@")
  expect(shown()).toEqual(["GROQ_API_KEY", "NEW_KEY"])
  run.tell({ type: "picked", name: "GROQ_API_KEY" })
  expect(now).toEqual({ draft: "$GROQ_API_KEY ", sent: [] })
})

it("[NAMEDSECRET-015|test|only-when-written] stays shut for a message that was put back", () => {
  const { gateway, run } = chat("")
  for (const text of ["", "ask @groq", "", "ask @groq"]) run.typed(text)
  expect(run.snapshot().at).toBe("closed")
  expect(gateway.list).not.toHaveBeenCalled()
})
