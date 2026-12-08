import assert from "node:assert/strict"
import type { AgentHandle, PersonClient } from "../src/index.ts"

export async function teamWith(owner: PersonClient, membershipId: string | undefined) {
  assert.ok(membershipId, "a member has a membership")
  const before = await owner.groups.list()
  const root = before.groups.find((group) => group.parentId === null)
  assert.ok(root, "the organization's groups have a root")
  const team = await owner.groups.create(before.revision, root.id, "team")
  await owner.groups.addMember(team.revision, team.groupId, membershipId)
  return { before, groupId: team.groupId, rootId: root.id }
}

export async function teamChannel(
  person: PersonClient,
  agent: AgentHandle,
  groupId: string,
  requestId: string,
) {
  const listed = (await person.agents.list()).agents.find(
    (each) => each.agent === agent.kind,
  )
  assert.ok(listed?.defaultModel, `the gateway offers ${agent.kind} with a model`)
  return person.channels.create({
    requestId,
    name: "team work",
    agent: agent.kind,
    model: listed.defaultModel,
    coordinator: false,
    owner: { kind: "group", id: groupId },
  })
}
