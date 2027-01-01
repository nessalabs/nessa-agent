import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { closedStep, stepOn } from "./secret-step"
import { describe, expect, it } from "vitest"
import { findSecrets, isSecretName, nextName, secretName } from "./find-secrets"
import { namesWrittenIn, withKeysNamed } from "./named-text"

interface Limits {
  readonly minLength?: number
  readonly maxLength: number
  readonly pattern?: string
}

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
    [`AIza${mixed.slice(0, 35)}`, "Google", "GOOGLE_API_KEY"],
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
  const plainId = "0f3a9c11-d27b-4846-90aa-92cd71ef3b6c"
  it.each([
    [`HF_KEY="${value}:${hex.slice(0, 40)}"`, "Higgsfield", "HF_KEY"],
    [`my Higgsfield key is ${value}`, "Higgsfield", "HF_API_KEY"],
    [`mistral api key: ${value}`, "Mistral", "MISTRAL_API_KEY"],
    [`export ACME_TOKEN=${value}`, undefined, "ACME_TOKEN"],
    [`{ "acmeApiKey": "${value}" }`, undefined, "ACME_API_KEY"],
    [`my higgsfield key:\n${value}`, "Higgsfield", "HF_API_KEY"],
    [`HF_KEY=\n${value}`, "Higgsfield", "HF_KEY"],
    [`Here is the key for higgsfield: ${value}`, "Higgsfield", "HF_API_KEY"],
    [`my higgsfield api key - ${value}`, "Higgsfield", "HF_API_KEY"],
    [`the key ${value} works`, undefined, "API_KEY"],
    [`MY_AI_KEY=sk-proj-${mixed}`, "OpenAI", "MY_AI_KEY"],
    [`api_key=sk-proj-${mixed}`, "OpenAI", "OPENAI_API_KEY"],
    [`HIGGSFIELD_API_KEY=${plainId}`, "Higgsfield", "HIGGSFIELD_API_KEY"],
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
  "the idempotency key is 550e8400-e29b-41d4-a716-446655440000",
  "the secret src/desktop12/v123/A1b2C3/panes/e5",
  "const token = makeToken(user1,42,a7)",
  "SSH_KEY=/Users/me123/.ssh/id_ed25519",
  "cache key: build-2026-12-26-linux-x64",
  "s3 key: logs.2024.12.26.host-01.json.gz",
  "key: arn:aws:iam::123456789012:role/x",
  "ssh key SHA256:3n9kQ1mPzR7tVx2LbY5cWd8FgH4jKs6",
  "the key 2026-12-26T10:15:30.123Z.log",
])("[NAMEDSECRET-001|test|what-is-not-a-key] %s", (text) => {
  expect(findSecrets(text)).toEqual([])
})

describe("[NAMEDSECRET-005|test|no-part-of-the-key-is-left]", () => {
  const start = mixed.slice(0, 22)
  const end = mixed.slice(30, 48)
  it.each([
    [`my aws secret is ${start}/${end}`, `${start}/${end}`],
    [`AWS_SECRET_ACCESS_KEY=/${start}+${end}/x`, `/${start}+${end}/x`],
    [`PASSWORD=${start}!${end}`, `${start}!${end}`],
    [`DB_PASSWORD="${start}#%${end}&"`, `${start}#%${end}&`],
    [`my key is ${start}!`, start],
    [`{key:${start},next:1}`, start],
    [`https://a.co/v1?api_key=${start}&page=2`, start],
    [`call(api_key=${start}, 2)`, start],
  ])("%s", (text, value) => {
    expect(findSecrets(text).map((one) => one.value)).toEqual([value])
  })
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

it("keeps to the limits the gateway has for a name and a key", () => {
  const schema = JSON.parse(
    readFileSync(resolve("protocol/product/areas/machines/schema.json"), "utf8"),
  ) as { $defs: Record<string, { properties: Record<string, Limits> }> }
  const { name, value } = schema.$defs.SecretSetParams.properties
  expect(name.maxLength).toBe(64)
  const longest = "A".repeat(name.maxLength)
  expect(new RegExp(name.pattern ?? "").test(longest)).toBe(true)
  expect([isSecretName(longest), isSecretName(`${longest}A`)]).toEqual([true, false])
  const asked = (key: string) => {
    const open = stepOn(closedStep, {
      type: "draft",
      text: "@vault",
      word: { from: 0, to: 6, query: "vault" },
    }).step
    const row = stepOn(open, { type: "new-key" }).step
    const typed = stepOn(row, { type: "pasted", row: 0, value: key }).step
    return stepOn(typed, { type: "keep", keepIn: "memory" }).step.at
  }
  for (const [length, at] of [
    [(value.minLength ?? 0) - 1, "asking"],
    [value.minLength ?? 0, "keeping"],
    [value.maxLength, "keeping"],
    [value.maxLength + 1, "asking"],
  ] as const)
    expect(asked("k".repeat(length)), String(length)).toBe(at)
})

it("[NAMEDSECRET-001|test|quoted-whole] keeps what ends a quoted key and drops what ends the sentence", () => {
  const key = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4"
  const values = (text: string) => findSecrets(text).map(({ value }) => value)
  expect(values(`ACME_TOKEN="${key})"`)).toEqual([`${key})`])
  expect(values(`my key is '${key}.'`)).toEqual([`${key}.`])
  expect(values(`(ACME_TOKEN=${key})`)).toEqual([key])
  expect(values(`my key is ${key}.`)).toEqual([key])
  expect(values(`("ACME_TOKEN=${key})"`)).toEqual([key])
})
