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

export type UnmanagedReason = "provider" | "local"

export type Invited =
  | { readonly managed: false; readonly reason?: UnmanagedReason }
  | ({
      readonly managed: true
      readonly keeper: InviteKeeper
      readonly invites: readonly WaitingInvite[]
    } & (
      | { readonly whole: true; readonly next?: undefined }
      | { readonly whole: false; readonly next?: string }
    ))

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
  | { readonly type: "open"; readonly email?: string }
  | { readonly type: "draft"; readonly draft: InviteDraft }
  | { readonly type: "cancel" }
  | { readonly type: "send"; readonly fits: InviteFits }
  | { readonly type: "withdraw"; readonly id: string }
  | { readonly type: "settled"; readonly seq: number }
  | { readonly type: "refused"; readonly seq: number; readonly code: string | undefined }

export const initialInvites: InvitesState = { kind: "idle", seq: 0 }

export const emptyInvite: InviteDraft = { email: "", name: "", role: "member" }

const DAY = 86_400

export type InviteFault = "email" | "name"
export type InviteFits = (invite: InviteToSend) => InviteFault | undefined

export function inviteToSend(draft: InviteDraft): InviteToSend {
  const name = draft.name.trim()
  return {
    email: draft.email,
    role: draft.role,
    ...(name.length > 0 ? { name } : {}),
  }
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
      return state.kind === "idle"
        ? {
            kind: "drafting",
            draft: event.email ? { ...emptyInvite, email: event.email } : emptyInvite,
            seq,
          }
        : state
    case "draft":
      return state.kind === "drafting"
        ? { kind: "drafting", draft: event.draft, seq }
        : state
    case "cancel":
      return state.kind === "drafting" ? { kind: "idle", seq } : state
    case "send": {
      if (state.kind !== "drafting") return state
      const invite = inviteToSend(state.draft)
      return event.fits(invite) === undefined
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
