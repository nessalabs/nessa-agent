export type InviteRole = "member" | "admin"

export const inviteRoles: readonly InviteRole[] = ["member", "admin"]

export interface WaitingInvite {
  readonly id: string
  readonly email: string
  readonly role: InviteRole
  readonly name?: string
  readonly expiresAt?: number
}

export type InviteKeeper = "gateway" | "provider"

export type Invited =
  | { readonly managed: false }
  | {
      readonly managed: true
      readonly keeper: InviteKeeper
      readonly invites: readonly WaitingInvite[]
      readonly whole: boolean
    }

export interface InviteDraft {
  readonly email: string
  readonly name: string
  readonly role: InviteRole
}

export interface InviteToSend {
  readonly email: string
  readonly role: InviteRole
  readonly name?: string
}

export type InviteChange =
  | {
      readonly kind: "invite"
      readonly draft: InviteDraft
      readonly invite: InviteToSend
    }
  | { readonly kind: "withdraw"; readonly id: string }

export interface InviteRefusal {
  readonly code: string | undefined
  readonly change: InviteChange["kind"]
}

export type InvitesState = { readonly seq: number } & (
  | { readonly kind: "idle"; readonly refusal?: InviteRefusal }
  | {
      readonly kind: "drafting"
      readonly draft: InviteDraft
      readonly refusal?: InviteRefusal
    }
  | { readonly kind: "sending"; readonly change: InviteChange }
)

export type InvitesEvent =
  | { readonly type: "open" }
  | { readonly type: "draft"; readonly draft: InviteDraft }
  | { readonly type: "cancel" }
  | { readonly type: "send" }
  | { readonly type: "withdraw"; readonly id: string }
  | { readonly type: "settled"; readonly seq: number }
  | { readonly type: "refused"; readonly seq: number; readonly code: string | undefined }

export const initialInvites: InvitesState = { kind: "idle", seq: 0 }

export const emptyInvite: InviteDraft = { email: "", name: "", role: "member" }

const EMAIL_BYTES = 254
export const INVITE_NAME_LENGTH = 64
const DAY = 86_400

export function inviteToSend(draft: InviteDraft): InviteToSend | undefined {
  const email = draft.email.trim()
  const at = email.indexOf("@")
  if (at <= 0 || at !== email.lastIndexOf("@") || at === email.length - 1)
    return undefined
  if (/\s/.test(email) || new TextEncoder().encode(email).length > EMAIL_BYTES)
    return undefined
  const name = draft.name.trim()
  return { email, role: draft.role, ...(name.length > 0 ? { name } : {}) }
}

export function lapseWords(expiresAt: number | undefined, now: number): string {
  if (expiresAt === undefined) return ""
  const left = expiresAt - now
  if (left <= 0) return "lapsed"
  if (left < DAY) return "lapses today"
  const days = Math.ceil(left / DAY)
  return days === 1 ? "1 day left" : `${days} days left`
}

export function inviteDetail(invite: WaitingInvite, now: number): string {
  const role = invite.role === "admin" ? "Admin" : "Member"
  const lapse = lapseWords(invite.expiresAt, now)
  return lapse ? `${role} · ${lapse}` : role
}

function send(state: InvitesState, change: InviteChange): InvitesState {
  return { kind: "sending", change, seq: state.seq + 1 }
}

export function invitesReducer(state: InvitesState, event: InvitesEvent): InvitesState {
  const { seq } = state
  switch (event.type) {
    case "open":
      return state.kind === "idle" ? { kind: "drafting", draft: emptyInvite, seq } : state
    case "draft":
      return state.kind === "drafting"
        ? { kind: "drafting", draft: event.draft, seq }
        : state
    case "cancel":
      return state.kind === "drafting" ? { kind: "idle", seq } : state
    case "send": {
      const invite = state.kind === "drafting" ? inviteToSend(state.draft) : undefined
      return state.kind === "drafting" && invite
        ? send(state, { kind: "invite", draft: state.draft, invite })
        : state
    }
    case "withdraw":
      return state.kind === "idle"
        ? send(state, { kind: "withdraw", id: event.id })
        : state
    case "settled":
      return state.kind === "sending" && seq === event.seq ? { kind: "idle", seq } : state
    case "refused": {
      if (state.kind !== "sending" || seq !== event.seq) return state
      const refusal = { code: event.code, change: state.change.kind }
      return state.change.kind === "invite"
        ? { kind: "drafting", draft: state.change.draft, refusal, seq }
        : { kind: "idle", refusal, seq }
    }
  }
}
