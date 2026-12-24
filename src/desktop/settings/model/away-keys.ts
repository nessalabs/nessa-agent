export interface AwayKeyStanding {
  readonly agent: string
  readonly saved: boolean
}

export type AwayKeyRefusal =
  | "away_key_not_taken"
  | "away_key_storage_unavailable"
  | "away_key_audit_unavailable"
  | "vault_locked"
  | "invalid_request"
  | "forbidden"
  | "unauthorized"
  | "temporarily_unavailable"
  | "unanswered"

export type AwayKeysTold =
  | { readonly ok: true; readonly keys: readonly AwayKeyStanding[] }
  | { readonly ok: false; readonly refusal: AwayKeyRefusal }

interface KeyPage {
  readonly name: string
  readonly at: string
  readonly hint: string
}

const keyPages: Readonly<Record<string, KeyPage>> = {
  claude: {
    name: "the Claude Console",
    at: "https://platform.claude.com/settings/keys",
    hint: "sk-ant-…",
  },
}

export function keyPage(agent: string): KeyPage | undefined {
  return Object.hasOwn(keyPages, agent) ? keyPages[agent] : undefined
}

const words: Record<AwayKeyRefusal, string> = {
  away_key_not_taken: "This agent can’t sign in with a key.",
  away_key_storage_unavailable: "Couldn’t read or change the saved key. Try again.",
  away_key_audit_unavailable:
    "Couldn’t keep a record of this. Check whether the key changed, then try again.",
  vault_locked: "Nessa is locked. Unlock it, then try again.",
  invalid_request: "That doesn’t look like a whole API key. Copy it again.",
  forbidden: "This window isn’t allowed to change keys.",
  unauthorized: "This window isn’t allowed to change keys.",
  temporarily_unavailable: "The gateway is busy. Try again.",
  unanswered: "The gateway didn’t answer. Try again.",
}

export function awayKeyWords(refusal: AwayKeyRefusal): string {
  return words[refusal]
}
