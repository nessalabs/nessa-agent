import copies from "./startup-refusals.json"

export type StartupRefusalReason =
  "not-provisioned" | "not-ready" | "still-starting" | "not-listening" | "wrong-stage"

export type NamedStartupSentence =
  | "not-provisioned"
  | "not-ready"
  | "still-starting"
  | "not-listening"
  | "install-required"

export type StartupCodeKey =
  | "not-provisioned"
  | "not-ready"
  | "not-listening"
  | "wrong-stage"
  | "document-unserved"
  | "script-unserved"
  | "still-compiling"
  | "runtime"
  | "host"

function owned(value: object, key: string): unknown {
  if (!Object.hasOwn(value, key)) return undefined
  return (value as Record<string, unknown>)[key]
}

export type StageMismatch = {
  readonly bundle: string
  readonly requested: string
}

function sentence(key: string): string {
  const value = owned(copies, key)
  if (typeof value !== "string" || value.length === 0)
    throw new Error(`startup sentence ${key} is not text`)
  return value
}

export function startupLine(): string {
  return sentence("line")
}

export function startupCode(key: StartupCodeKey): string {
  const table = owned(copies, "code")
  if (typeof table !== "object" || table === null)
    throw new Error("startup codes are missing")
  const value = owned(table, key)
  if (typeof value !== "string" || !/^STARTUP_[A-Z]+$/.test(value))
    throw new Error(`startup code ${key} is not a code`)
  return value
}

function fill(key: string, values: Readonly<Record<string, string>>): string {
  return Object.entries(values).reduce(
    (text, [name, value]) => text.replaceAll(`{${name}}`, value),
    sentence(key),
  )
}

export function startupRefusalSentence(reason: NamedStartupSentence): string {
  return sentence(reason)
}

export function wrongStageSentence(stages: StageMismatch | null | undefined): string {
  if (!stages) return sentence("wrong-stage-plain")
  return fill("wrong-stage", stages)
}

export class HostRefusalError extends Error {
  readonly reason: StartupRefusalReason
  readonly bundle?: string
  readonly requested?: string

  constructor(reason: StartupRefusalReason, stages?: StageMismatch) {
    super(
      reason === "wrong-stage"
        ? wrongStageSentence(stages)
        : startupRefusalSentence(reason),
    )
    this.name = "HostRefusalError"
    this.reason = reason
    this.bundle = stages?.bundle
    this.requested = stages?.requested
  }
}

function textField(value: object, key: string): string | undefined {
  if (!Object.hasOwn(value, key)) return undefined
  const field = (value as Record<string, unknown>)[key]
  return typeof field === "string" && field.length > 0 ? field : undefined
}

export function hostRefusalFromInvoke(value: unknown): HostRefusalError | undefined {
  if (typeof value !== "object" || value === null) return undefined
  const reason = textField(value, "reason")
  if (
    reason === "not-provisioned" ||
    reason === "not-ready" ||
    reason === "still-starting" ||
    reason === "not-listening"
  )
    return new HostRefusalError(reason)
  if (reason !== "wrong-stage") return undefined
  const bundle = textField(value, "bundle")
  const requested = textField(value, "requested")
  if (!bundle || !requested) return undefined
  return new HostRefusalError("wrong-stage", { bundle, requested })
}
