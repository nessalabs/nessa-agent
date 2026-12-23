import { mkdirSync, renameSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { waitFor, type PersonClient } from "../../src/index.ts"

export const ADDED_MODEL = "gpt-6-eval-override"

type Listed = Awaited<ReturnType<PersonClient["agents"]["list"]>>

export function addedModelOverride() {
  return {
    models: [
      {
        provider: "openai",
        modelId: ADDED_MODEL,
        displayName: "GPT-6 Eval Override",
        input: { text: true, image: false, audio: false },
        output: { text: true, image: false, audio: false },
        toolUse: true,
        reasoning: { effortLevels: ["low", "high"] },
        fastMode: true,
        maxContextWindowTokens: 400000,
        maxOutputTokens: 64000,
        knowledgeCutoff: "2026-06-30",
        documentationUrl: "https://example.invalid/gpt-6-eval-override",
      },
    ],
    prices: [
      {
        provider: "openai",
        model: ADDED_MODEL,
        input: 1000000,
        cacheRead: 100000,
        cacheWrite: { "30m": 1250000, "12h": 2500000 },
        output: 4000000,
        serverToolUse: 10000000000,
        maxOutputTokens: 64000,
        maxServerToolUses: 20,
        maxInputTokens: 400000,
      },
    ],
  }
}

export function writeOverride(namespace: string, document: unknown) {
  const directory = join(namespace, "catalog")
  mkdirSync(directory, { recursive: true, mode: 0o700 })
  const staged = join(directory, `.override-${process.pid}.json`)
  writeFileSync(
    staged,
    typeof document === "string" ? document : JSON.stringify(document),
    { mode: 0o600 },
  )
  renameSync(staged, join(directory, "override.json"))
}

export function addedModel(listed: Listed) {
  return listed.agents
    .flatMap((agent) => agent.models.map((model) => ({ agent: agent.agent, model })))
    .find(({ model }) => model.modelId === ADDED_MODEL)
}

export function listedWhen(
  client: PersonClient,
  holds: (listed: Listed) => boolean,
  abort: AbortSignal,
  what: string,
): Promise<Listed> {
  return waitFor(() => client.calls.agents.list(), holds, abort, what)
}
