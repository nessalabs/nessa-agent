export const VIEW_MAX_AGE_MIN = 10
export const PEOPLE_PAGE = 32

export type Role = "admin" | "member"
export type Standing = "active" | "suspended"
export type RuleKey = "listed" | "sharingOut" | "sharingIn"

export interface OrgRule {
  readonly listed: boolean
  readonly sharingOut: boolean
  readonly sharingIn: boolean
}

export interface Organization {
  readonly id: string
  readonly name: string
  readonly state: "joined" | "leaving"
  readonly rule: OrgRule
  readonly admin?: string
}

export interface OrgInvite {
  readonly id: string
  readonly name: string
  readonly expiresInDays: number
}

export interface Person {
  readonly id: string
  readonly name: string
  readonly email: string
  readonly org: string
  readonly standing: Standing
}

export interface Team {
  readonly id: string
  readonly name: string
  readonly org: string
  readonly people: number
}

export interface EnterpriseMock {
  readonly kind: "alone" | "enterprise"
  readonly name: string
  readonly you: string
  readonly yourOrg: string
  readonly orgRole: Role
  readonly viewAgeMin: number
  readonly revision: number
  readonly orgs: readonly Organization[]
  readonly invites: readonly OrgInvite[]
  readonly people: readonly Person[]
  readonly teams: readonly Team[]
  readonly admins: readonly string[]
  readonly nextId: number
}

export type Refusal =
  | "not_allowed"
  | "name_empty"
  | "enterprise_last_admin"
  | "enterprise_of_one"
  | "enterprise_has_orgs"
  | "org_not_joined"
  | "own_org"
  | "not_own_org"
  | "person_unknown"
  | "self"
  | "invite_unknown"
  | "identity_source_mismatch"
  | "enterprise_view_too_old"

export type JoinCode = "match" | "mismatch"

export type EnterpriseChange =
  | {
      readonly kind: "createEnterprise"
      readonly name: string
      readonly invites: readonly string[]
    }
  | { readonly kind: "joinEnterprise"; readonly code: JoinCode }
  | { readonly kind: "renameEnterprise"; readonly name: string }
  | { readonly kind: "deleteEnterprise" }
  | { readonly kind: "createOrg"; readonly name: string; readonly admin: string }
  | { readonly kind: "renameOrg"; readonly org: string; readonly name: string }
  | { readonly kind: "removeOrg"; readonly org: string }
  | { readonly kind: "leaveEnterprise" }
  | { readonly kind: "inviteOrg"; readonly name: string }
  | { readonly kind: "renameInvite"; readonly invite: string; readonly name: string }
  | { readonly kind: "withdrawInvite"; readonly invite: string }
  | { readonly kind: "setRule"; readonly key: RuleKey; readonly on: boolean }
  | { readonly kind: "renamePerson"; readonly person: string; readonly name: string }
  | { readonly kind: "suspendPerson"; readonly person: string }
  | { readonly kind: "restorePerson"; readonly person: string }
  | { readonly kind: "removePerson"; readonly person: string }
  | { readonly kind: "addAdmin"; readonly person: string }
  | { readonly kind: "removeAdmin"; readonly person: string }

export type Outcome =
  | { readonly kind: "committed"; readonly state: EnterpriseMock }
  | { readonly kind: "refused"; readonly refusal: Refusal }

export const fresh = (state: EnterpriseMock) => state.viewAgeMin <= VIEW_MAX_AGE_MIN

export const yourOrg = (state: EnterpriseMock): Organization | undefined =>
  state.orgs.find((org) => org.id === state.yourOrg)

export const isAdmin = (state: EnterpriseMock) => state.admins.includes(state.you)

export const isOrgAdmin = (state: EnterpriseMock) => state.orgRole === "admin"

export const orgOf = (state: EnterpriseMock, id: string) =>
  state.orgs.find((org) => org.id === id)

export const runsOrg = (state: EnterpriseMock, id: string, person: string) =>
  orgOf(state, id)?.admin === person ||
  (id === state.yourOrg && person === state.you && isOrgAdmin(state))

export const discoverable = (state: EnterpriseMock, id: string) => {
  if (id === state.yourOrg) return true
  const org = orgOf(state, id)
  return org !== undefined && org.state === "joined" && org.rule.listed
}

export const orgsOf = (state: EnterpriseMock, person: Person): readonly string[] => [
  person.org,
  ...state.orgs
    .filter((org) => org.admin === person.id && org.id !== person.org)
    .map((org) => org.id),
]

export const membersOf = (state: EnterpriseMock, id: string): readonly Person[] =>
  state.people.filter((person) => orgsOf(state, person).includes(id))

export const seenIn = (state: EnterpriseMock, person: Person): string | undefined =>
  orgsOf(state, person).find((org) => discoverable(state, org))

const ENTERPRISE_ONLY: ReadonlySet<EnterpriseChange["kind"]> = new Set([
  "deleteEnterprise",
  "createOrg",
  "renameOrg",
  "removeOrg",
  "leaveEnterprise",
  "inviteOrg",
  "renameInvite",
  "withdrawInvite",
  "addAdmin",
  "removeAdmin",
])

const ALONE_ONLY: ReadonlySet<EnterpriseChange["kind"]> = new Set([
  "createEnterprise",
  "joinEnterprise",
])

const OWN_ORG_ADMIN: ReadonlySet<EnterpriseChange["kind"]> = new Set([
  "createEnterprise",
  "joinEnterprise",
  "leaveEnterprise",
  "setRule",
])

const DEFAULT_RULE: OrgRule = { listed: true, sharingOut: true, sharingIn: true }

const named = (name: string) => name.trim()

function aloneFrom(state: EnterpriseMock, people: readonly Person[]): EnterpriseMock {
  const own = yourOrg(state)
  const ownAdmins = people
    .filter((person) => runsOrg(state, state.yourOrg, person.id))
    .map((person) => person.id)
  return {
    ...state,
    kind: "alone",
    name: own?.name ?? state.name,
    orgs: own ? [{ ...own, state: "joined" }] : [],
    invites: [],
    people,
    teams: state.teams.filter((team) => team.org === state.yourOrg),
    admins: ownAdmins,
  }
}

function refusalFor(
  state: EnterpriseMock,
  change: EnterpriseChange,
): Refusal | undefined {
  if (state.kind === "alone" && ENTERPRISE_ONLY.has(change.kind))
    return "enterprise_of_one"
  if (state.kind === "enterprise" && ALONE_ONLY.has(change.kind))
    return "enterprise_has_orgs"
  if (OWN_ORG_ADMIN.has(change.kind) ? !isOrgAdmin(state) : !isAdmin(state))
    return "not_allowed"
  if (
    !fresh(state) &&
    state.kind === "enterprise" &&
    (change.kind === "createOrg" || change.kind === "inviteOrg")
  )
    return "enterprise_view_too_old"
  if ("name" in change && named(change.name) === "") return "name_empty"
  switch (change.kind) {
    case "renameOrg":
    case "removeOrg": {
      const org = orgOf(state, change.org)
      if (!org || org.state !== "joined") return "org_not_joined"
      if (change.kind === "removeOrg" && org.id === state.yourOrg) return "own_org"
      return undefined
    }
    case "deleteEnterprise":
      return state.orgs.length > 1 ? "enterprise_has_orgs" : undefined
    case "renameInvite":
    case "withdrawInvite":
      return state.invites.some((invite) => invite.id === change.invite)
        ? undefined
        : "invite_unknown"
    case "renamePerson":
    case "suspendPerson":
    case "restorePerson":
    case "removePerson":
    case "addAdmin":
    case "removeAdmin":
    case "createOrg": {
      const id = change.kind === "createOrg" ? change.admin : change.person
      const person = state.people.find((each) => each.id === id)
      if (!person) return "person_unknown"
      if (
        id === state.you &&
        (change.kind === "suspendPerson" || change.kind === "removePerson")
      )
        return "self"
      const lastAdmin = state.admins.length === 1 && state.admins[0] === id
      if (
        lastAdmin &&
        (change.kind === "removeAdmin" ||
          change.kind === "suspendPerson" ||
          change.kind === "removePerson")
      )
        return "enterprise_last_admin"
      return undefined
    }
    case "joinEnterprise":
      return change.code === "mismatch" ? "identity_source_mismatch" : undefined
    default:
      return undefined
  }
}

export const ownOrgChange = (change: EnterpriseChange) => OWN_ORG_ADMIN.has(change.kind)

const JOINED_ORGS: readonly Organization[] = [
  { id: "org-orbit", name: "Orbit", state: "joined", rule: DEFAULT_RULE },
  {
    id: "org-northwind",
    name: "Northwind",
    state: "joined",
    rule: { listed: false, sharingOut: true, sharingIn: true },
  },
]

const JOINED_PEOPLE: readonly Person[] = [
  {
    id: "pe-amara",
    name: "Amara Osei",
    email: "amara@orbit.dev",
    org: "org-orbit",
    standing: "active",
  },
  {
    id: "pe-kenji",
    name: "Kenji Mori",
    email: "kenji@orbit.dev",
    org: "org-orbit",
    standing: "active",
  },
]

const JOINED_ADMINS: readonly string[] = ["pe-amara"]

function apply(state: EnterpriseMock, change: EnterpriseChange): EnterpriseMock {
  const id = (prefix: string) => `${prefix}-${state.nextId}`
  const next = { ...state, revision: state.revision + 1, nextId: state.nextId + 1 }
  const people = (update: (person: Person) => Person | undefined, who: string) =>
    state.people.flatMap((person) => {
      if (person.id !== who) return [person]
      const changed = update(person)
      return changed ? [changed] : []
    })
  switch (change.kind) {
    case "createEnterprise":
      return {
        ...next,
        kind: "enterprise",
        name: named(change.name),
        invites: change.invites
          .map(named)
          .filter((name) => name !== "")
          .map((name, at) => ({
            id: `inv-${state.nextId}-${at}`,
            name,
            expiresInDays: 7,
          })),
      }
    case "joinEnterprise":
      return {
        ...next,
        kind: "enterprise",
        name: "Acme Group",
        orgs: [...state.orgs, ...JOINED_ORGS],
        people: [...state.people, ...JOINED_PEOPLE],
        admins: JOINED_ADMINS,
      }
    case "renameEnterprise":
      return state.kind === "alone"
        ? {
            ...next,
            name: named(change.name),
            orgs: state.orgs.map((org) =>
              org.id === state.yourOrg ? { ...org, name: named(change.name) } : org,
            ),
          }
        : { ...next, name: named(change.name) }
    case "deleteEnterprise":
    case "leaveEnterprise":
      return aloneFrom(next, membersOf(state, state.yourOrg))
    case "createOrg":
      return {
        ...next,
        orgs: [
          ...state.orgs,
          {
            id: id("org"),
            name: named(change.name),
            state: "joined",
            rule: DEFAULT_RULE,
            admin: change.admin,
          },
        ],
      }
    case "renameOrg":
      return {
        ...next,
        orgs: state.orgs.map((org) =>
          org.id === change.org ? { ...org, name: named(change.name) } : org,
        ),
      }
    case "removeOrg":
      return {
        ...next,
        orgs: state.orgs.map((org) =>
          org.id === change.org ? { ...org, state: "leaving" } : org,
        ),
      }
    case "inviteOrg":
      return {
        ...next,
        invites: [
          ...state.invites,
          { id: id("inv"), name: named(change.name), expiresInDays: 7 },
        ],
      }
    case "renameInvite":
      return {
        ...next,
        invites: state.invites.map((invite) =>
          invite.id === change.invite ? { ...invite, name: named(change.name) } : invite,
        ),
      }
    case "withdrawInvite":
      return {
        ...next,
        invites: state.invites.filter((invite) => invite.id !== change.invite),
      }
    case "setRule":
      return {
        ...next,
        orgs: state.orgs.map((org) =>
          org.id === state.yourOrg
            ? { ...org, rule: { ...org.rule, [change.key]: change.on } }
            : org,
        ),
      }
    case "renamePerson":
      return {
        ...next,
        people: people(
          (person) => ({ ...person, name: named(change.name) }),
          change.person,
        ),
      }
    case "suspendPerson":
      return {
        ...next,
        people: people((person) => ({ ...person, standing: "suspended" }), change.person),
        admins: state.admins.filter((admin) => admin !== change.person),
      }
    case "restorePerson":
      return {
        ...next,
        people: people((person) => ({ ...person, standing: "active" }), change.person),
      }
    case "removePerson":
      return {
        ...next,
        people: people(() => undefined, change.person),
        admins: state.admins.filter((admin) => admin !== change.person),
      }
    case "addAdmin":
      return state.admins.includes(change.person)
        ? state
        : { ...next, admins: [...state.admins, change.person] }
    case "removeAdmin":
      return { ...next, admins: state.admins.filter((admin) => admin !== change.person) }
  }
}

export function decide(state: EnterpriseMock, change: EnterpriseChange): Outcome {
  const refusal = refusalFor(state, change)
  if (refusal) return { kind: "refused", refusal }
  return { kind: "committed", state: apply(state, change) }
}

export function findPeople(
  state: EnterpriseMock,
  query: string,
  pages: number,
): { readonly rows: readonly Person[]; readonly more: boolean; readonly total: number } {
  const needle = query.trim().toLocaleLowerCase()
  const visible = state.people.filter((person) => {
    if (seenIn(state, person) === undefined) return false
    return (
      needle === "" ||
      person.name.toLocaleLowerCase().includes(needle) ||
      person.email.includes(needle)
    )
  })
  const shown = visible.slice(0, pages * PEOPLE_PAGE)
  return { rows: shown, more: shown.length < visible.length, total: visible.length }
}

export type ShareBlock = "sharing_out_off" | "sharing_in_off" | "view_too_old" | "leaving"

export type OutwardBlock = "sharing_out_off" | "view_too_old"

export function outwardBlock(state: EnterpriseMock): OutwardBlock | undefined {
  if (!fresh(state)) return "view_too_old"
  if (yourOrg(state)?.rule.sharingOut === false) return "sharing_out_off"
  return undefined
}

export function shareBlock(state: EnterpriseMock, org: string): ShareBlock | undefined {
  if (org === state.yourOrg) return undefined
  const theirs = orgOf(state, org)
  if (!yourOrg(state) || !theirs || theirs.state !== "joined") return "leaving"
  return outwardBlock(state) ?? (theirs.rule.sharingIn ? undefined : "sharing_in_off")
}
