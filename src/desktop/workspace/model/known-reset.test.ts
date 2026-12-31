import { expect, it } from "vitest"
import { astra, summary } from "../testing"
import { knownReset } from "./known-reset"
import { emptyTranscript, type Transcript } from "./transcript"

const limited = (
  resetsAtClientMs: number | undefined,
  recovery = "timed_reset",
): Transcript =>
  ({
    ...emptyTranscript,
    messages: [{ usageLimit: { recovery, resetsAtClientMs } }],
  }) as unknown as Transcript

const sessions = {
  a: summary("a", "p", 1),
  b: summary("b", "p", 1),
  codex: summary("codex", "p", 1, "idle", { model: astra }),
}

it("[CHATREMIND-005|test|only-its-own-agents-limit] knows the latest reset ahead of the chat's own agent", () => {
  const transcripts = { a: limited(50), b: limited(80), codex: limited(200) }
  const known = (id: string, now: number) =>
    knownReset({ sessions, transcripts }, id, now)
  expect(known("a", 10)).toBe(80)
  expect(known("codex", 10)).toBe(200)
  expect(known("a", 80)).toBeNull()
  expect(known("gone", 10)).toBeNull()
  expect(
    knownReset(
      { sessions, transcripts: { a: limited(undefined), b: limited(90, "other") } },
      "a",
      10,
    ),
  ).toBeNull()
})
