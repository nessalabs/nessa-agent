import {
  findSecrets,
  isSecretName,
  nextName,
  secretName,
  type FoundSecret,
} from "./find-secrets"
import type { Answered, SavedSecret, SavedSecrets } from "./named-secrets"
import { withKeysNamed } from "./named-text"
import { withVaultNamed } from "./vault-word"

export type KeepIn = "memory" | "vault"

export type SecretRefusal =
  | "secret_name_taken"
  | "secret_limit_reached"
  | "secret_not_found"
  | "vault_locked"
  | "audit_unavailable"
  | "unavailable"
  | "not_allowed"
  | "unanswered"

export type StepProblem = SecretRefusal | "key_missing" | "name_missing" | "name_twice"

export interface StepRow {
  readonly value: string
  readonly service: string | undefined
  readonly name: string
}

interface Open {
  readonly attempt: number
  readonly goal: "send" | "insert"
  readonly text: string
  readonly rows: readonly StepRow[]
  readonly problem?: { readonly why: StepProblem; readonly row: number }
}

export interface Picking {
  readonly at: "picking"
  readonly attempt: number
  readonly text: string
  readonly saved?: readonly SavedSecret[]
  readonly locked: boolean
  readonly why?: SecretRefusal
}

export type SecretStep =
  | { readonly at: "closed"; readonly attempt: number }
  | Picking
  | (Open & { readonly at: "asking" })
  | (Open & { readonly at: "unlocking" })
  | (Open & { readonly at: "keeping"; readonly keepIn: KeepIn })

export type StepEvent =
  | {
      readonly type: "send"
      readonly text: string
      readonly found: readonly FoundSecret[]
    }
  | { readonly type: "vault"; readonly text: string }
  | {
      readonly type: "listed"
      readonly attempt: number
      readonly told: Answered<SavedSecrets>
    }
  | { readonly type: "picked"; readonly name: string }
  | { readonly type: "new-key" }
  | { readonly type: "open-vault" }
  | { readonly type: "pasted"; readonly row: number; readonly value: string }
  | { readonly type: "named"; readonly row: number; readonly name: string }
  | { readonly type: "not-a-key"; readonly row: number }
  | { readonly type: "keep"; readonly keepIn: KeepIn }
  | { readonly type: "back" }
  | { readonly type: "draft"; readonly text: string }
  | { readonly type: "unlocked"; readonly attempt: number; readonly open: boolean }
  | { readonly type: "kept"; readonly attempt: number }
  | {
      readonly type: "refused"
      readonly attempt: number
      readonly row: number
      readonly why: SecretRefusal
    }

export type StepEffect =
  | { readonly type: "list"; readonly attempt: number }
  | { readonly type: "insert"; readonly was: string; readonly text: string }
  | { readonly type: "unlock"; readonly attempt: number }
  | {
      readonly type: "keep"
      readonly attempt: number
      readonly keepIn: KeepIn
      readonly rows: readonly StepRow[]
    }
  | {
      readonly type: "send"
      readonly was: string
      readonly text: string
      readonly names: readonly string[]
    }

export interface StepTurn {
  readonly step: SecretStep
  readonly effect?: StepEffect
}

export const closedStep: SecretStep = { at: "closed", attempt: 0 }

const stay = (step: SecretStep): StepTurn => ({ step })
const close = (step: SecretStep): StepTurn => ({
  step: { at: "closed", attempt: step.attempt + 1 },
})

function ask(open: Open, change: Partial<Open> = {}): StepTurn {
  const { attempt, goal, text, rows, problem } = { ...open, ...change }
  return {
    step: { at: "asking", attempt, goal, text, rows, ...(problem ? { problem } : {}) },
  }
}

export const isWholeKey = (value: string) => /^[!-~]{20,2048}$/.test(value)

export function pasted(row: StepRow, text: string): StepRow {
  const value = text.trim()
  const found = findSecrets(value).find((secret) => secret.value === value)
  const name = row.name || (found?.name ?? (value ? "API_KEY" : ""))
  return { value, service: found?.service, name }
}

function pickOn(step: Picking, event: StepEvent): StepTurn {
  const { attempt, text } = step
  switch (event.type) {
    case "listed":
      return {
        step: event.told.ok
          ? {
              at: "picking",
              attempt,
              text,
              saved: event.told.value.items,
              locked: event.told.value.vaultLocked,
            }
          : { at: "picking", attempt, text, locked: false, why: event.told.why },
      }
    case "picked":
      return {
        ...close(step),
        effect: { type: "insert", was: text, text: withVaultNamed(text, event.name) },
      }
    case "new-key":
      return ask({
        attempt: attempt + 1,
        goal: "insert",
        text,
        rows: [{ value: "", service: undefined, name: "" }],
      })
    case "open-vault":
      return { step, effect: { type: "unlock", attempt } }
    case "unlocked":
      return event.open ? { step, effect: { type: "list", attempt } } : stay(step)
    default:
      return stay(step)
  }
}

function problemIn({ goal, rows }: Open): Open["problem"] {
  const keyless =
    goal === "insert" ? rows.findIndex(({ value }) => !isWholeKey(value)) : -1
  if (keyless >= 0) return { why: "key_missing", row: keyless }
  const missing = rows.findIndex(({ name }) => !isSecretName(name))
  if (missing >= 0) return { why: "name_missing", row: missing }
  const twice = rows.findIndex(
    ({ name }, at) => rows.findIndex((other) => other.name === name) < at,
  )
  return twice >= 0 ? { why: "name_twice", row: twice } : undefined
}

function keep(step: Open, keepIn: KeepIn): StepTurn {
  const { attempt, goal, text, rows } = step
  return {
    step: { at: "keeping", attempt, goal, text, rows, keepIn },
    effect: { type: "keep", attempt, keepIn, rows },
  }
}

export function stepOn(step: SecretStep, event: StepEvent): StepTurn {
  if (event.type === "send") {
    if (step.at === "picking") return stepOn(close(step).step, event)
    if (step.at !== "closed") return stay(step)
    if (event.found.length === 0)
      return {
        step,
        effect: { type: "send", was: event.text, text: event.text, names: [] },
      }
    const rows = event.found.map(({ value, service, name }) => ({ value, service, name }))
    return ask({ attempt: step.attempt, goal: "send", text: event.text, rows })
  }
  if (event.type === "vault") {
    if (step.at !== "closed") return stay(step)
    const { attempt } = step
    return {
      step: { at: "picking", attempt, text: event.text, locked: false },
      effect: { type: "list", attempt },
    }
  }
  if (step.at === "closed") return stay(step)
  if (event.type === "draft" && step.at === "picking" && event.text !== step.text)
    return event.text.trimEnd() === step.text.trimEnd()
      ? stay({ ...step, text: event.text })
      : close(step)
  if (event.type === "draft") return event.text === step.text ? stay(step) : close(step)
  if (event.type === "back") return step.at === "unlocking" ? stay(step) : close(step)
  if ("attempt" in event && event.attempt !== step.attempt) return stay(step)
  if (step.at === "picking") return pickOn(step, event)
  if (step.at === "asking")
    switch (event.type) {
      case "named":
        return ask(step, {
          problem: undefined,
          rows: step.rows.map((row, at) =>
            at === event.row ? { ...row, name: secretName(event.name) } : row,
          ),
        })
      case "pasted":
        return ask(step, {
          problem: undefined,
          rows: step.rows.map((row, at) =>
            at === event.row ? pasted(row, event.value) : row,
          ),
        })
      case "not-a-key": {
        if (step.goal === "insert") return stay(step)
        const rows = step.rows.filter((_, at) => at !== event.row)
        if (rows.length > 0) return ask(step, { rows, problem: undefined })
        return {
          ...close(step),
          effect: { type: "send", was: step.text, text: step.text, names: [] },
        }
      }
      case "keep": {
        const problem = problemIn(step)
        if (problem) return ask(step, { problem })
        const attempt = step.attempt + 1
        const { goal, text, rows } = step
        return event.keepIn === "vault"
          ? {
              step: { at: "unlocking", attempt, goal, text, rows },
              effect: { type: "unlock", attempt },
            }
          : keep({ attempt, goal, text, rows }, "memory")
      }
      default:
        return stay(step)
    }
  if (step.at === "unlocking") {
    if (event.type !== "unlocked") return stay(step)
    return event.open ? keep(step, "vault") : ask(step)
  }
  if (event.type === "refused") {
    const names = new Set(step.rows.map(({ name }) => name))
    const rows =
      event.why === "secret_name_taken"
        ? step.rows.map((row, at) =>
            at === event.row ? { ...row, name: nextName(row.name, names) } : row,
          )
        : step.rows
    return ask(step, { rows, problem: { why: event.why, row: event.row } })
  }
  if (event.type === "kept" && step.goal === "insert")
    return {
      ...close(step),
      effect: {
        type: "insert",
        was: step.text,
        text: withVaultNamed(step.text, step.rows[0]?.name ?? ""),
      },
    }
  if (event.type === "kept")
    return {
      ...close(step),
      effect: {
        type: "send",
        was: step.text,
        text: withKeysNamed(step.text, step.rows),
        names: step.rows.map(({ name }) => name),
      },
    }
  return stay(step)
}
