import type { EnterpriseMock, Organization, Person, Team } from "./enterprise-mock"

export type Scenario = "alone" | "admin" | "member" | "stale" | "sharingOff" | "lastOrg"

export const scenarios: readonly Scenario[] = [
  "alone",
  "admin",
  "member",
  "stale",
  "sharingOff",
  "lastOrg",
]

const first = [
  "Saurav",
  "Arjun",
  "Mira",
  "Lena",
  "Jonas",
  "Priya",
  "Tomás",
  "Kofi",
  "Ines",
  "Yuki",
  "Noor",
  "Elif",
  "Mateo",
  "Hana",
  "Ravi",
  "Sofia",
  "Owen",
  "Zara",
  "Felix",
  "Ada",
]
const last = [
  "Panthee",
  "Rao",
  "Klein",
  "Berg",
  "Weiss",
  "Shah",
  "Ruiz",
  "Mensah",
  "Costa",
  "Sato",
]

const ON = { listed: true, sharingOut: true, sharingIn: true }

const orgs: readonly Organization[] = [
  { id: "org-nessa", name: "Nessa Labs", state: "joined", rule: ON },
  { id: "org-orbit", name: "Orbit", state: "joined", rule: ON },
  {
    id: "org-northwind",
    name: "Northwind",
    state: "joined",
    rule: { listed: false, sharingOut: true, sharingIn: true },
  },
  {
    id: "org-halden",
    name: "Halden Studio",
    state: "joined",
    rule: { listed: true, sharingOut: true, sharingIn: false },
  },
  { id: "org-quarry", name: "Quarry", state: "leaving", rule: ON },
]

const sizes: Readonly<Record<string, number>> = {
  "org-nessa": 14,
  "org-orbit": 41,
  "org-northwind": 9,
  "org-halden": 23,
  "org-quarry": 6,
}

const domains: Readonly<Record<string, string>> = {
  "org-nessa": "nessalabs.ai",
  "org-orbit": "orbit.dev",
  "org-northwind": "northwind.io",
  "org-halden": "halden.studio",
  "org-quarry": "quarry.co",
}

function peopleOf(org: Organization, offset: number): Person[] {
  return Array.from({ length: sizes[org.id] ?? 0 }, (_, at) => {
    const n = offset + at
    const given = first[n % first.length] as string
    const family = last[(Math.floor(n / first.length) + n) % last.length] as string
    const id = `pe-${org.id.slice(4)}-${at}`
    return {
      id,
      name: `${given} ${family}`,
      email: `${given
        .toLowerCase()
        .normalize("NFD")
        .replace(/[^a-z]/g, "")}.${family.toLowerCase()}@${domains[org.id]}`,
      org: org.id,
      standing: org.id === "org-orbit" && at === 4 ? "suspended" : "active",
    }
  })
}

const people: readonly Person[] = orgs.flatMap((org, at) =>
  peopleOf(
    org,
    orgs.slice(0, at).reduce((sum, each) => sum + (sizes[each.id] ?? 0), 0),
  ),
)

const teams: readonly Team[] = [
  { id: "t-design", name: "Design", org: "org-nessa", people: 7 },
  { id: "t-eng", name: "Engineering", org: "org-nessa", people: 9 },
  { id: "t-research", name: "Research", org: "org-orbit", people: 12 },
  { id: "t-growth", name: "Growth", org: "org-orbit", people: 8 },
  { id: "t-brand", name: "Brand", org: "org-halden", people: 5 },
  { id: "t-ops", name: "Operations", org: "org-northwind", people: 4 },
]

const YOU = "pe-nessa-0"

const enterprise: EnterpriseMock = {
  kind: "enterprise",
  name: "Acme Group",
  you: YOU,
  yourOrg: "org-nessa",
  orgRole: "admin",
  viewAgeMin: 2,
  revision: 41,
  orgs,
  invites: [{ id: "inv-1", name: "Fieldwork", expiresInDays: 6 }],
  people,
  teams,
  admins: [YOU, "pe-orbit-0"],
  nextId: 100,
}

export function fixture(scenario: Scenario): EnterpriseMock {
  switch (scenario) {
    case "admin":
      return enterprise
    case "member":
      return { ...enterprise, orgRole: "member", admins: ["pe-orbit-0"] }
    case "stale":
      return { ...enterprise, viewAgeMin: 14 }
    case "sharingOff":
      return {
        ...enterprise,
        orgs: enterprise.orgs.map((org) =>
          org.id === enterprise.yourOrg
            ? { ...org, rule: { ...org.rule, sharingOut: false } }
            : org,
        ),
      }
    case "alone":
    case "lastOrg": {
      const own = orgs[0] as Organization
      return {
        ...enterprise,
        kind: scenario === "alone" ? "alone" : "enterprise",
        name: scenario === "alone" ? own.name : enterprise.name,
        orgs: [own],
        invites: [],
        people: people.filter((person) => person.org === own.id),
        teams: teams.filter((team) => team.org === own.id),
        admins: [YOU],
        revision: 3,
      }
    }
  }
}
