import { connectClient } from "../lib/gateway-stack.mjs"
import { INSTANCE } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "groups",
  default: 1,
  what: "an organization's groups changed by two admins at once: two edits made from the same revision save one and refuse the other revision_conflict; a group with children and the root are refused; the window puts its own person in a group and takes it out; a member is put in and taken out; the groups made are deleted",
  after: 310,
}

/**
 * groups: the owner's own client and the desktop window, both organization
 * admins, make a group and a child under it. Both rename the child from the
 * same revision at once: one is saved and the other is refused
 * revision_conflict with the revision now. Deleting the parent (it has a
 * child) and the root are refused. The window puts its own person in the
 * child and takes it out again. An issued member is put in the child,
 * listed there, and taken out; then both groups are deleted and the list is
 * back to what it was.
 */
export default async function groupsStep(run, step, failures) {
  const owner = await connectClient(run.stack.gateway, INSTANCE)
  const panel = await connectClient(run.stack.gateway, INSTANCE, "panel")
  const base = `stress-g${step.index}-s${run.knobs.seed}`
  const refusal = (promise) =>
    promise.then(
      () => "saved",
      (error) => {
        for (let each = error; each; each = each.cause) if (each.code) return each.code
        return String(error)
      },
    )
  try {
    const before = await owner.groups.list()
    const root = before.groups[0]
    if (!root || root.parentId !== null)
      failures.push("the organization's groups do not start with its root")
    const team = await owner.groups.create(before.revision, root.id, `${base} team`)
    const child = await panel.groups.create(team.revision, team.groupId, `${base} child`)

    // Two admins, one revision: exactly one rename is saved.
    const [first, second] = await Promise.allSettled([
      owner.groups.rename(child.revision, child.groupId, `${base} by owner`),
      panel.groups.rename(child.revision, child.groupId, `${base} by window`),
    ])
    const saved = [first, second].filter((each) => each.status === "fulfilled")
    const conflicted = [first, second].filter(
      (each) => each.status === "rejected" && each.reason?.code === "revision_conflict",
    )
    if (saved.length !== 1 || conflicted.length !== 1)
      failures.push(
        `two renames from one revision: ${saved.length} saved, ${conflicted.length} revision_conflict`,
      )
    let revision = saved[0]?.value.revision ?? child.revision
    if (conflicted[0] && conflicted[0].reason.details?.revision !== revision)
      failures.push("revision_conflict does not name the revision now")

    const expect = async (what, promise, code) => {
      const got = await refusal(promise)
      if (got !== code) failures.push(`${what}: ${got}, not ${code}`)
    }
    await expect(
      "deleting a group with a child",
      owner.groups.delete(revision, team.groupId),
      "group_has_children",
    )
    await expect(
      "deleting the root",
      owner.groups.delete(revision, root.id),
      "group_root_fixed",
    )
    const session = await panel.auth.session()
    const joined = await refusal(
      panel.groups.addMember(revision, child.groupId, session.membershipId),
    )
    if (joined !== "saved")
      failures.push(`the window putting its own person in a group: ${joined}`)
    else {
      const listed = await owner.groups.members(child.groupId)
      if (listed.members.length !== 1)
        failures.push(
          `the window's own person put in the child is listed as ${JSON.stringify(listed.members)}`,
        )
      else if (listed.members[0].membershipId === session.membershipId)
        failures.push("the child holds the window itself, not the person it stands for")
      const offered = (await panel.channels.ownerChoices()).owners
      if (!offered.some((each) => each.owner.id === child.groupId))
        failures.push("the window does not reach the child its person was put in")
      revision = (await owner.groups.list()).revision
      revision = (
        await panel.groups.removeMember(revision, child.groupId, session.membershipId)
      ).revision
    }

    const { organizationId, gatewayId } = session
    const principalId = `${base}-member`
    const membershipId = `${principalId}-membership`
    await owner.credentials.issue({
      principal: { id: principalId, kind: "integration" },
      membership: {
        id: membershipId,
        principalId,
        organizationId,
        role: "member",
        state: "active",
      },
      expiresAt: null,
      grants: [{ action: "server.read", resource: { organizationId, id: gatewayId } }],
    })
    revision = (await owner.groups.list()).revision
    revision = (await panel.groups.addMember(revision, child.groupId, membershipId))
      .revision
    const members = await owner.groups.members(child.groupId)
    if (!members.members.some((each) => each.membershipId === membershipId))
      failures.push("the member put in the child is not listed there")
    revision = (await owner.groups.removeMember(revision, child.groupId, membershipId))
      .revision

    revision = (await owner.groups.delete(revision, child.groupId)).revision
    await panel.groups.delete(revision, team.groupId)
    const after = await owner.groups.list()
    const ids = (list) => list.groups.map((each) => each.id).join()
    if (ids(after) !== ids(before))
      failures.push("the groups made by the step are still listed after deleting them")
  } finally {
    owner.close()
    panel.close()
  }
}
