export type KeyProvider = "anthropic" | "openai"

export const keyProviders: readonly KeyProvider[] = ["anthropic", "openai"]

export const providerNames: Readonly<Record<KeyProvider, string>> = {
  anthropic: "Anthropic",
  openai: "OpenAI",
}

export interface ModelKeys {
  readonly revision: number
  readonly keys: readonly KeyProvider[]
  readonly organizationKeys?: readonly KeyProvider[]
}

export type KeyHolder = "team" | "organization" | "none"

export function keyHolder(read: ModelKeys, provider: KeyProvider): KeyHolder {
  if (read.keys.includes(provider)) return "team"
  return read.organizationKeys?.includes(provider) ? "organization" : "none"
}

export type KeyChange =
  | { readonly kind: "set"; readonly provider: KeyProvider; readonly key: string }
  | { readonly kind: "clear"; readonly provider: KeyProvider }

export interface KeyRefusal {
  readonly code: string | undefined
  readonly change: KeyChange["kind"]
  readonly provider: KeyProvider
}

export type ModelKeysState = { readonly seq: number } & (
  | { readonly kind: "idle"; readonly refusal?: KeyRefusal }
  | {
      readonly kind: "adding"
      readonly provider: KeyProvider
      readonly key: string
      readonly refusal?: KeyRefusal
    }
  | { readonly kind: "sending"; readonly change: KeyChange }
)

export type ModelKeysEvent =
  | { readonly type: "add"; readonly provider: KeyProvider }
  | { readonly type: "key"; readonly key: string }
  | { readonly type: "cancel" }
  | { readonly type: "save" }
  | { readonly type: "clear"; readonly provider: KeyProvider }
  | { readonly type: "settled"; readonly seq: number }
  | { readonly type: "refused"; readonly seq: number; readonly code: string | undefined }

export const initialModelKeys: ModelKeysState = { kind: "idle", seq: 0 }

const MAX_KEY_BYTES = 512

export function keyReady(key: string): boolean {
  const trimmed = key.trim()
  return (
    trimmed.length > 0 &&
    trimmed.length <= MAX_KEY_BYTES &&
    [...trimmed].every((char) => char >= "!" && char <= "~")
  )
}

function send(state: ModelKeysState, change: KeyChange): ModelKeysState {
  return { kind: "sending", change, seq: state.seq + 1 }
}

export function modelKeysReducer(
  state: ModelKeysState,
  event: ModelKeysEvent,
): ModelKeysState {
  const { seq } = state
  switch (event.type) {
    case "add":
      return state.kind === "sending"
        ? state
        : { kind: "adding", provider: event.provider, key: "", seq }
    case "key":
      return state.kind === "adding" ? { ...state, key: event.key } : state
    case "cancel":
      return state.kind === "adding" ? { kind: "idle", seq } : state
    case "save":
      return state.kind === "adding" && keyReady(state.key)
        ? send(state, { kind: "set", provider: state.provider, key: state.key.trim() })
        : state
    case "clear":
      return state.kind === "idle"
        ? send(state, { kind: "clear", provider: event.provider })
        : state
    case "settled":
      return state.kind === "sending" && seq === event.seq ? { kind: "idle", seq } : state
    case "refused": {
      if (state.kind !== "sending" || seq !== event.seq) return state
      const { change } = state
      const refusal = { code: event.code, change: change.kind, provider: change.provider }
      return change.kind === "set"
        ? { kind: "adding", provider: change.provider, key: change.key, refusal, seq }
        : { kind: "idle", refusal, seq }
    }
  }
}
