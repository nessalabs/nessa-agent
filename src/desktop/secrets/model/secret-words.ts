import type { StepProblem, StepRow } from "./secret-step"

const words: Record<StepProblem, string> = {
  key_missing: "Paste the whole key.",
  name_missing: "Give it a name that starts with a letter.",
  name_twice: "Give each key its own name.",
  secret_name_taken: "Another key already has that name. Try this one.",
  secret_limit_reached:
    "There’s no room for another key. Delete one in Settings › Security.",
  secret_not_found: "That key is gone. Try again.",
  vault_locked: "Nessa is locked. Try again to unlock it.",
  audit_unavailable: "Couldn’t keep a record of this. Try again.",
  unavailable: "Couldn’t keep the key. Try again.",
  not_allowed: "This window isn’t allowed to keep keys.",
  unanswered: "The gateway didn’t answer. Try again.",
}

export const problemWords = (why: StepProblem) => words[why]

export const problemOfOneKey = (why: StepProblem) =>
  why === "secret_name_taken"
    ? "Another key is already saved under this name."
    : why === "not_allowed"
      ? "This window isn’t allowed to change keys."
      : words[why]

export function stepTitle(rows: readonly StepRow[]): string {
  const [first] = rows
  if (rows.length > 1) return `${rows.length} API keys in this message`
  const service = first?.service
  if (!service) return "This looks like an API key"
  return `This looks like ${/^[aeioux]/i.test(service) ? "an" : "a"} ${service} key`
}

export const chooseFirst = "Choose what to do with the key first"

export const maskedKey = (value: string) => `${value.slice(0, 7)}…${value.slice(-4)}`
