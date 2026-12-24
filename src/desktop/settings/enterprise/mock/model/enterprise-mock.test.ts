import { describe, expect, it } from "vitest"
import {
  decide,
  findPeople,
  discoverable,
  isAdmin,
  membersOf,
  runsOrg,
  seenIn,
  shareBlock,
  PEOPLE_PAGE,
  type EnterpriseChange,
  type EnterpriseMock,
} from "./enterprise-mock"
import { fixture, scenarios, type Scenario } from "./enterprise-fixture"

function changes(state: EnterpriseMock): EnterpriseChange[] {
  const other = state.orgs.find((org) => org.id !== state.yourOrg)
  const leaving = state.orgs.find((org) => org.state === "leaving")
  const admin = state.admins[0] ?? state.you
  const someone = state.people.find((person) => !state.admins.includes(person.id))
  const invite = state.invites[0]
  return [
    { kind: "createEnterprise", name: "Acme", invites: ["Orbit", " "] },
    { kind: "createEnterprise", name: " ", invites: [] },
    { kind: "joinEnterprise", code: "match" },
    { kind: "joinEnterprise", code: "mismatch" },
    { kind: "renameEnterprise", name: "Acme Holdings" },
    { kind: "renameEnterprise", name: "" },
    { kind: "deleteEnterprise" },
    { kind: "createOrg", name: "Fieldwork", admin },
    { kind: "createOrg", name: "Ghost", admin: "pe-nobody" },
    { kind: "renameOrg", org: state.yourOrg, name: "Nessa" },
    ...(other ? [{ kind: "renameOrg", org: other.id, name: "Renamed" } as const] : []),
    ...(other ? [{ kind: "removeOrg", org: other.id } as const] : []),
    ...(leaving ? [{ kind: "renameOrg", org: leaving.id, name: "Back" } as const] : []),
    { kind: "removeOrg", org: state.yourOrg },
    { kind: "leaveEnterprise" },
    { kind: "inviteOrg", name: "Fieldwork" },
    ...(invite
      ? [
          { kind: "renameInvite", invite: invite.id, name: "Field" } as const,
          { kind: "withdrawInvite", invite: invite.id } as const,
        ]
      : []),
    { kind: "withdrawInvite", invite: "inv-none" },
    { kind: "setRule", key: "listed", on: false },
    { kind: "setRule", key: "sharingIn", on: false },
    { kind: "renamePerson", person: admin, name: "Saurav P." },
    { kind: "suspendPerson", person: admin },
    { kind: "removePerson", person: admin },
    { kind: "removeAdmin", person: admin },
    ...(someone
      ? [
          { kind: "addAdmin", person: someone.id } as const,
          { kind: "suspendPerson", person: someone.id } as const,
          { kind: "restorePerson", person: someone.id } as const,
          { kind: "removePerson", person: someone.id } as const,
        ]
      : []),
  ]
}

function invariants(before: EnterpriseMock, after: EnterpriseMock) {
  const fail = (why: string) => {
    throw new Error(why)
  }
  if (after !== before && after.revision !== before.revision + 1) fail("revision skipped")
  if (!after.orgs.some((org) => org.id === after.yourOrg)) fail("your organization went")
  if (after.kind === "alone" && (after.orgs.length !== 1 || after.invites.length > 0))
    fail("an enterprise of one holds others")
  if (
    after.kind === "alone" &&
    after.orgs.find((org) => org.id === after.yourOrg)?.name !== after.name
  )
    fail("an organization on its own shows another name")
  const found = findPeople(after, "", 1000).rows
  if (found.some((person) => seenIn(after, person) === undefined))
    fail("search shows someone from an organization it may not")
  for (const org of after.orgs)
    if (
      discoverable(after, org.id) &&
      membersOf(after, org.id).some((person) => !found.includes(person))
    )
      fail("search misses someone an organization it may show holds")
  if (
    after.kind === "alone" &&
    [...after.admins].sort().join() !==
      after.people
        .filter((person) => runsOrg(after, after.yourOrg, person.id))
        .map((person) => person.id)
        .sort()
        .join()
  )
    fail("an organization on its own is run by someone other than its admins")
  if (
    before.kind === "alone" &&
    after.kind === "enterprise" &&
    after.name !== before.name &&
    after.admins.includes(after.you) &&
    !before.admins.includes(after.you)
  )
    fail("joining made you an enterprise admin")
  if (after.kind === "enterprise" && after.admins.length === 0)
    fail("no enterprise admin")
  if (!after.admins.every((id) => after.people.some((person) => person.id === id)))
    fail("an admin who is not a person")
  for (const org of before.orgs)
    if (
      org.state === "leaving" &&
      after.orgs.find((each) => each.id === org.id)?.state === "joined"
    )
      fail("a leaving organization came back")
}

function explore(start: EnterpriseMock, depth: number): number {
  let reached = 0
  const walk = (state: EnterpriseMock, left: number) => {
    reached += 1
    if (left === 0) return
    for (const change of changes(state)) {
      const outcome = decide(state, change)
      if (outcome.kind === "refused") continue
      invariants(state, outcome.state)
      walk(outcome.state, left - 1)
    }
  }
  walk(start, depth)
  return reached
}

const REFUSALS: readonly (readonly [string, EnterpriseChange, string])[] = [
  ["admin", { kind: "renameEnterprise", name: "  " }, "name_empty"],
  [
    "admin",
    { kind: "createEnterprise", name: "Acme", invites: [] },
    "enterprise_has_orgs",
  ],
  [
    "alone",
    { kind: "createOrg", name: "Fieldwork", admin: "pe-nessa-0" },
    "enterprise_of_one",
  ],
  ["alone", { kind: "joinEnterprise", code: "mismatch" }, "identity_source_mismatch"],
  ["admin", { kind: "deleteEnterprise" }, "enterprise_has_orgs"],
  ["admin", { kind: "removeOrg", org: "org-nessa" }, "own_org"],
  ["admin", { kind: "renameOrg", org: "org-none", name: "Ghost" }, "org_not_joined"],
  ["admin", { kind: "createOrg", name: "Ghost", admin: "pe-nobody" }, "person_unknown"],
  ["admin", { kind: "suspendPerson", person: "pe-nessa-0" }, "self"],
  ["admin", { kind: "withdrawInvite", invite: "inv-none" }, "invite_unknown"],
  [
    "stale",
    { kind: "createOrg", name: "Fieldwork", admin: "pe-nessa-0" },
    "enterprise_view_too_old",
  ],
  ["stale", { kind: "inviteOrg", name: "Fieldwork" }, "enterprise_view_too_old"],
  ["member", { kind: "addAdmin", person: "pe-orbit-1" }, "not_allowed"],
]

describe("enterprise mock state machine", () => {
  it.each(REFUSALS)("from %s refuses %o with %s", (scenario, change, refusal) => {
    expect(decide(fixture(scenario as Scenario), change)).toEqual({
      kind: "refused",
      refusal,
    })
  })

  it.each(scenarios.filter((each) => each !== "member"))(
    "holds every invariant on every path of three changes from %s",
    (scenario) => {
      expect(explore(fixture(scenario), 3)).toBeGreaterThan(1)
    },
  )

  it("refuses every change a member makes", () => {
    const member = fixture("member")
    for (const change of changes(member))
      expect(decide(member, change).kind).toBe("refused")
  })

  it("keeps the last enterprise admin", () => {
    let state = fixture("admin")
    const [first, second] = state.admins as [string, string]
    const removed = decide(state, { kind: "removeAdmin", person: second })
    if (removed.kind !== "committed") throw new Error("second admin stayed")
    state = removed.state
    expect(decide(state, { kind: "removeAdmin", person: first })).toEqual({
      kind: "refused",
      refusal: "enterprise_last_admin",
    })
  })

  it("takes enterprise changes away from an admin who removes themself", () => {
    const state = fixture("admin")
    const demoted = decide(state, { kind: "removeAdmin", person: state.you })
    if (demoted.kind !== "committed") throw new Error("could not step down")
    expect(isAdmin(demoted.state)).toBe(false)
    expect(decide(demoted.state, { kind: "renameEnterprise", name: "Acme" })).toEqual({
      kind: "refused",
      refusal: "not_allowed",
    })
    expect(
      decide(demoted.state, { kind: "setRule", key: "listed", on: false }).kind,
    ).toBe("committed")
  })

  it("keeps a rename made on its own through creating and deleting an enterprise", () => {
    let state = fixture("alone")
    const step = (change: EnterpriseChange) => {
      const outcome = decide(state, change)
      if (outcome.kind !== "committed") throw new Error(change.kind)
      state = outcome.state
    }
    step({ kind: "renameEnterprise", name: "Nessa" })
    step({ kind: "createEnterprise", name: "Acme", invites: [] })
    expect(state.orgs.find((org) => org.id === state.yourOrg)?.name).toBe("Nessa")
    step({ kind: "deleteEnterprise" })
    expect(state.name).toBe("Nessa")
  })

  it("leaves a leaving organization's people out of search", () => {
    const removed = decide(fixture("admin"), { kind: "removeOrg", org: "org-orbit" })
    if (removed.kind !== "committed") throw new Error("not removed")
    const all = findPeople(removed.state, "", 100)
    expect(all.rows.some((person) => person.org === "org-orbit")).toBe(false)
    expect(all.rows.some((person) => person.org === removed.state.yourOrg)).toBe(true)
  })

  it("keeps the joined enterprise's admins and only your organization's role", () => {
    const joined = decide(fixture("alone"), { kind: "joinEnterprise", code: "match" })
    if (joined.kind !== "committed") throw new Error("not joined")
    expect(isAdmin(joined.state)).toBe(false)
    expect(joined.state.orgRole).toBe("admin")
    expect(decide(joined.state, { kind: "renameEnterprise", name: "Mine" })).toEqual({
      kind: "refused",
      refusal: "not_allowed",
    })
  })

  it("finds someone from a hidden organization who runs a new one", () => {
    const created = decide(fixture("admin"), {
      kind: "createOrg",
      name: "Fieldwork",
      admin: "pe-northwind-0",
    })
    if (created.kind !== "committed") throw new Error("not created")
    const found = findPeople(created.state, "", 100).rows
    expect(found.some((person) => person.id === "pe-northwind-0")).toBe(true)
  })

  it("leaves your organization's admins running it after you leave", () => {
    let state = fixture("admin")
    for (const change of [
      { kind: "removeAdmin", person: state.you },
      { kind: "leaveEnterprise" },
    ] as const) {
      const outcome = decide(state, change)
      if (outcome.kind !== "committed") throw new Error(change.kind)
      state = outcome.state
    }
    expect(isAdmin(state)).toBe(true)
    expect(decide(state, { kind: "renameEnterprise", name: "Nessa Labs" }).kind).toBe(
      "committed",
    )
  })

  it("counts the person who runs a new organization among its people", () => {
    const state = fixture("admin")
    const created = decide(state, {
      kind: "createOrg",
      name: "Fieldwork",
      admin: "pe-orbit-3",
    })
    if (created.kind !== "committed") throw new Error("not created")
    const org = created.state.orgs.find((each) => each.name === "Fieldwork")
    if (!org) throw new Error("no organization")
    expect(membersOf(created.state, org.id).map((person) => person.id)).toEqual([
      "pe-orbit-3",
    ])
    expect(runsOrg(created.state, org.id, "pe-orbit-3")).toBe(true)
  })

  it("refuses adding organizations past the view's maximum age", () => {
    expect(decide(fixture("stale"), { kind: "inviteOrg", name: "Fieldwork" })).toEqual({
      kind: "refused",
      refusal: "enterprise_view_too_old",
    })
  })

  it("leaves a hidden organization's people out of search and pages by 32", () => {
    const state = fixture("admin")
    const first = findPeople(state, "", 1)
    expect(PEOPLE_PAGE).toBe(32)
    expect(first.rows).toHaveLength(32)
    expect(first.more).toBe(true)
    const all = findPeople(state, "", 10)
    expect(all.rows.some((person) => person.org === "org-northwind")).toBe(false)
    expect(all.more).toBe(false)
  })

  it("says why an organization cannot be shared with", () => {
    expect(shareBlock(fixture("admin"), "org-halden")).toBe("sharing_in_off")
    expect(shareBlock(fixture("admin"), "org-quarry")).toBe("leaving")
    expect(shareBlock(fixture("admin"), "org-orbit")).toBeUndefined()
    expect(shareBlock(fixture("stale"), "org-orbit")).toBe("view_too_old")
    expect(shareBlock(fixture("sharingOff"), "org-orbit")).toBe("sharing_out_off")
    expect(shareBlock(fixture("sharingOff"), "org-nessa")).toBeUndefined()
  })
})
