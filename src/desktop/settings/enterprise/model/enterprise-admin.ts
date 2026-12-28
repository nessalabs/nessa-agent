export type InviteRef = string

export interface InviteRow {
  readonly invite: InviteRef
  readonly organizationName: string
  readonly issuedBy: { readonly person: string; readonly name: string } | null
  readonly expiresAtMs: number
}

export interface InviteRows {
  readonly invites: readonly InviteRow[]
  readonly complete: boolean
}

export interface SentInvite {
  readonly invite: InviteRef
  readonly token: string
  readonly fingerprint: string
  readonly expiresAtMs: number
}

export interface InspectedInvite {
  readonly enterpriseName: string
  readonly organizationName: string
  readonly expiresAtMs: number
  readonly authorityOrigin: string
  readonly fingerprint: string
}

export interface WaitingInvite {
  readonly token: string
  readonly invite: InspectedInvite
}

export type Standing = "active" | "suspended" | "removed"

export interface DirectoryPerson {
  readonly person: string
  readonly name: string
  readonly email: string | null
  readonly standing: Standing
  readonly organizations: readonly {
    readonly organization: string
    readonly name: string
  }[]
}

export interface PeoplePage {
  readonly people: readonly DirectoryPerson[]
  readonly after: string | null
}

export interface AdminRow {
  readonly person: string
  readonly name: string | null
  readonly organizationName: string | null
}

export type AdminChange =
  | {
      readonly kind: "invite"
      readonly organizationName: string
      readonly expiresAtMs: number
    }
  | { readonly kind: "withdrawInvite"; readonly invite: InviteRef }
  | { readonly kind: "setAdmins"; readonly admins: readonly string[] }

export type AdminAnswer = { readonly invite?: SentInvite }

export const PEOPLE_PAGE = 32

export const addAdmin = (admins: readonly string[], person: string): readonly string[] =>
  admins.includes(person) ? admins : [...admins, person]
