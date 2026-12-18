export type InviteRef = string

export interface InviteRow {
  readonly invite: InviteRef
  readonly organizationName: string
  readonly issuedBy: { readonly person: string; readonly name: string }
  readonly expiresAtMs: number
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
  readonly name: string
  readonly organization: string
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

export type JoinCode =
  | "invite_token_invalid"
  | "enterprise_refused"
  | "enterprise_unavailable"
  | "invite_expired"
  | "identity_source_mismatch"
  | "org_already_in_enterprise"

export const PEOPLE_PAGE = 32

export const addAdmin = (admins: readonly string[], person: string): readonly string[] =>
  admins.includes(person) ? admins : [...admins, person]

export const removeAdmin = (
  admins: readonly string[],
  person: string,
): readonly string[] | "enterprise_last_admin" => {
  const rest = admins.filter((each) => each !== person)
  return rest.length === 0 ? "enterprise_last_admin" : rest
}

export const newerPage = (
  shown: PeoplePage | undefined,
  next: PeoplePage,
): PeoplePage => ({
  people: [
    ...(shown?.people ?? []),
    ...next.people.filter(
      (person) => !shown?.people.some((each) => each.person === person.person),
    ),
  ],
  after: next.after,
})
