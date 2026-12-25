import assert from "node:assert/strict"
import type { AgentHandle, PersonClient } from "../src/index.ts"

export async function teamWith(owner: PersonClient, membershipId: string | undefined) {
  assert.ok(membershipId, "a member has a membership")
  const before = await owner.organization.listGroups()
  const root = before.items.find((group) => group.parentId === null)
  assert.ok(root, "the organization's groups have a root")
  const team = await owner.organization.createGroup({
    ifRevision: before.revision,
    parentId: root.groupId,
    name: "team",
  })
  await owner.organization.addGroupMember({
    ifRevision: team.revision,
    groupId: team.groupId,
    membershipId,
  })
  return { before, groupId: team.groupId, rootId: root.groupId }
}

export async function teamChannel(
  person: PersonClient,
  agent: AgentHandle,
  groupId: string,
  requestId: string,
) {
  const listed = (await person.agents.list()).items.find(
    (each) => each.agent === agent.kind,
  )
  assert.ok(listed?.defaultModel, `the gateway offers ${agent.kind} with a model`)
  return person.projects
    .create(
      {
        name: "team work",
        agent: agent.kind,
        model: listed.defaultModel,
        coordinator: false,
        owner: { kind: "group", id: groupId },
      },
      { requestId },
    )
    .then(({ project: channel }) => channel)
}
