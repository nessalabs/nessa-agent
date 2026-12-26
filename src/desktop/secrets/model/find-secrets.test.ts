import { describe, expect, it } from "vitest"
import { findSecrets, isSecretName, nextName, secretName } from "./find-secrets"
import { namesWrittenIn, withKeysNamed } from "./named-text"

const mixed = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8s9T0u1V2w3X4y5Z6a7B8c9D0e1F2g3H4"
const hex = "0f3a9c11d27be84650aa92cd71ef3b6c".repeat(3)
const of = (text: string) =>
  findSecrets(text).map(({ value, service, name }) => [value, service, name])

describe("[NAMEDSECRET-001|test|known-formats] keys that say whose they are", () => {
  const keys: readonly [string, string, string][] = [
    [`sk-ant-api03-${mixed}`, "Anthropic", "ANTHROPIC_API_KEY"],
    [`sk-or-v1-${hex.slice(0, 64)}`, "OpenRouter", "OPENROUTER_API_KEY"],
    [`sk-proj-${mixed}-_x`, "OpenAI", "OPENAI_API_KEY"],
    [
      `sk-${mixed.slice(0, 20)}${"T3Blbk"}FJ${mixed.slice(20, 40)}`,
      "OpenAI",
      "OPENAI_API_KEY",
    ],
    [`sk_${hex.slice(0, 48)}`, "ElevenLabs", "ELEVENLABS_API_KEY"],
    [`AIza${mixed.slice(0, 35)}`, "Google", "GEMINI_API_KEY"],
    [`gsk_${mixed.slice(0, 52)}`, "Groq", "GROQ_API_KEY"],
    [`xai-${mixed}${mixed.slice(0, 12)}`, "xAI", "XAI_API_KEY"],
    [`hf_${mixed.slice(0, 34)}`, "Hugging Face", "HF_TOKEN"],
    [`r8_${mixed.slice(0, 37)}`, "Replicate", "REPLICATE_API_TOKEN"],
    [`pplx-${mixed.slice(0, 48)}`, "Perplexity", "PERPLEXITY_API_KEY"],
    [`ghp_${mixed.slice(0, 36)}`, "GitHub", "GITHUB_TOKEN"],
    [`sk_live_${mixed.slice(0, 24)}`, "Stripe", "STRIPE_SECRET_KEY"],
    [`0f3a9c11-d27b-4846-90aa-92cd71ef3b6c:${hex.slice(0, 32)}`, "fal", "FAL_KEY"],
  ]
  it.each(keys)("%s", (value, service, name) => {
    for (const text of [value, `use ${value}, please`, `"${value}"`, `(${value}).`])
      expect(of(text)).toEqual([[value, service, name]])
  })
})

describe("[NAMEDSECRET-001|test|named-by-what-stands-before-it] keys without a mark", () => {
  const value = mixed.slice(0, 40)
  it.each([
    [`HF_KEY="${value}:${hex.slice(0, 40)}"`, "Higgsfield", "HF_KEY"],
    [`my Higgsfield key is ${value}`, "Higgsfield", "HF_API_KEY"],
    [`mistral api key: ${value}`, "Mistral", "MISTRAL_API_KEY"],
    [`export ACME_TOKEN=${value}`, undefined, "ACME_TOKEN"],
    [`{ "acmeApiKey": "${value}" }`, undefined, "ACME_API_KEY"],
    [`the key ${value} works`, undefined, "API_KEY"],
    [`MY_AI_KEY=sk-proj-${mixed}`, "OpenAI", "MY_AI_KEY"],
    [`api_key=sk-proj-${mixed}`, "OpenAI", "OPENAI_API_KEY"],
  ])("%s", (text, service, name) => {
    const found = findSecrets(text)
    expect(found.map((one) => [one.service, one.name])).toEqual([[service, name]])
    const [start, end] = found[0]?.at[0] ?? [0, 0]
    expect(text.slice(start, end)).toBe(found[0]?.value)
  })
})

it.each([
  "OPENAI_API_KEY=your-api-key-goes-here-1234",
  "OPENAI_API_KEY=sk-proj-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
  "Authorization: Bearer $OPENAI_API_KEY",
  "const key = process.env.OPENAI_API_KEY_2024_v1",
  `commit ${hex.slice(0, 40)}`,
  `sha256: ${hex.slice(0, 64)}`,
  "id 0f3a9c11-d27b-4846-90aa-92cd71ef3b6c",
  "https://example.com/docs/keys/how-to-make-a-key-in-2026",
  "the key src/desktop/workspace/ui/panes/conversation-2026.tsx",
  "press the key combination-that-opens-the-window-123",
  "STRIPE_PUBLIC_KEY=a1B2c3D4e5F6g7H8i9J0k1L2",
  "monkey: a1B2c3D4e5F6g7H8i9J0k1L2",
  "sk-short",
  "task-ant-api03-is-a-branch-name-with-many-words",
])("[NAMEDSECRET-001|test|what-is-not-a-key] %s", (text) => {
  expect(findSecrets(text)).toEqual([])
})

it("[NAMEDSECRET-001|test|one-key-twice] is one key, and two keys get two names", () => {
  const one = `sk-proj-${mixed}`
  const other = `sk-proj-${mixed.split("").reverse().join("")}`
  const text = `${one} then ${other} then ${one}`
  const found = findSecrets(text)
  expect(found.map(({ name, at }) => [name, at.length])).toEqual([
    ["OPENAI_API_KEY", 2],
    ["OPENAI_API_KEY_2", 1],
  ])
  const named = withKeysNamed(text, found)
  expect(named.split("\n")[0]).toBe(
    "$OPENAI_API_KEY then $OPENAI_API_KEY_2 then $OPENAI_API_KEY",
  )
  expect(findSecrets(named)).toEqual([])
})

it("a long text without a key is read quickly", () => {
  const text = "key token secret abcdefghijklmnopqrstuvwxyz ".repeat(4_000)
  const start = performance.now()
  expect(findSecrets(text)).toEqual([])
  expect(performance.now() - start).toBeLessThan(1_000)
})

it("[NAMEDSECRET-005|test|only-the-name-is-sent] says once how a name is used", () => {
  const value = `sk-proj-${mixed}`
  const named = withKeysNamed(`try ${value}`, [{ value, name: "ONE" }])
  expect(named).toBe(
    "try $ONE\n\n$ONE is a key kept by Nessa. Run commands that need it with run_with_secrets.",
  )
  expect(withKeysNamed(named, [], ["ONE"])).toBe(named)
  expect(withKeysNamed("use $ONE and $TWO", [], ["ONE", "TWO"])).toContain(
    "$ONE and $TWO are keys kept by Nessa.",
  )
  const both = withKeysNamed("use $ONE and $TWO", [], ["ONE", "TWO"])
  expect(withKeysNamed(both, [], ["ONE", "TWO"])).toBe(both)
  expect(withKeysNamed("nothing", [])).toBe("nothing")
})

it("reads the names a message writes", () => {
  expect(namesWrittenIn("$ONE ${TWO_2} $ONE $three $5 $")).toEqual(["ONE", "TWO_2"])
})

it("keeps names to letters, digits and underscores", () => {
  expect(secretName("my key-2")).toBe("MY_KEY_2")
  expect(isSecretName("2_KEY")).toBe(false)
  expect(isSecretName("")).toBe(false)
  expect(nextName("KEY", new Set())).toBe("KEY_2")
  expect(nextName("KEY_2", new Set(["KEY_3"]))).toBe("KEY_4")
  expect(isSecretName(nextName("K".repeat(64), new Set()))).toBe(true)
})
