import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { as, groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "teamProfiles",
  needs: ["modelProvider"],
  default: 1,
  what: "a team chat runs only on a profile its team may use: with none it is refused profile_required, another team's profile is refused profile_not_usable, its own team's profile lets the agent answer; a profile in use is not removed, a member changes their team's profile but not the organization's, OpenCode and an unknown model are refused, a connector of another team is not attachable, an attached connector is not removed, the chat moves to the organization only with a profile the organization may use, and a team with a profile is not deleted",
  after: 310,
}

const expect = (failures, got, want, what) => {
  if (got !== want) failures.push(`${what}: ${got}, not ${want}`)
}

export default async function teamProfileStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "tp")
  const admin = group.admin
  const made = { groups: [], profiles: [], connectors: [] }
  try {
    const [member] = group.people
    const base = `stress-tp${step.index}-s${run.knobs.seed}`
    const listed = await admin.groups.list()
    const root = listed.groups.find((each) => each.parentId == null)
    const other = await admin.groups.create(listed.revision, root.id, `${base} other`)
    made.groups.push(other.groupId)
    const profileId = await group.profile()
    const { profiles } = await admin.team.profiles(group.groupId)
    const ours = profiles.find((each) => each.profileId === profileId)
    if (!ours) {
      failures.push("the team's profile is not listed for the team")
      return
    }
    const save = async (client, draft) => {
      const { revision } = await client.team.profiles()
      return client.team.saveProfile(revision, draft)
    }
    const theirs = await save(admin, {
      ownerId: other.groupId,
      name: `${base} theirs`,
      agent: ours.agent,
      model: ours.model,
    })
    made.profiles.push(theirs.profileId)
    const org = await save(admin, {
      ownerId: root.id,
      name: `${base} org`,
      agent: ours.agent,
      model: ours.model,
    })
    made.profiles.push(org.profileId)

    expect(
      failures,
      await refusal(
        save(admin, {
          ownerId: group.groupId,
          name: `${base} opencode`,
          agent: "opencode",
          model: ours.model,
        }),
      ),
      "profile_agent_unsupported",
      "a profile on OpenCode",
    )
    expect(
      failures,
      await refusal(
        save(admin, {
          ownerId: group.groupId,
          name: `${base} unknown`,
          agent: ours.agent,
          model: `${base}-no-such-model`,
        }),
      ),
      "profile_model_unknown",
      "a profile on a model the agent does not list",
    )
    expect(
      failures,
      await refusal(
        save(member.client, {
          profileId: ours.profileId,
          ownerId: group.groupId,
          name: `${base} renamed`,
          agent: ours.agent,
          model: ours.model,
          approvalMode: ours.approvalMode,
        }),
      ),
      "allowed",
      "a member renaming their team's profile",
    )
    expect(
      failures,
      await refusal(
        save(member.client, {
          profileId: org.profileId,
          ownerId: root.id,
          name: `${base} org renamed`,
          agent: ours.agent,
          model: ours.model,
          approvalMode: ours.approvalMode,
        }),
      ),
      "profile_forbidden",
      "a member changing the organization's profile",
    )
    expect(
      failures,
      await refusal(
        save(member.client, {
          profileId: ours.profileId,
          ownerId: group.groupId,
          name: `${base} renamed again`,
          agent: ours.agent,
          model: ours.model,
        }),
      ),
      "invalid_request",
      "an edit that does not name its approval mode",
    )
    const memberSees = (await member.client.team.profiles()).profiles.map(
      (each) => each.profileId,
    )
    if (memberSees.includes(theirs.profileId))
      failures.push("a member lists another team's profile")
    if (!memberSees.includes(org.profileId))
      failures.push("a member does not list the organization's profile")

    const channel = await group.channel(member, "profile")
    const conversationId = randomUUID()
    await member.client.conversation.create({
      conversationId,
      agent: run.stack.agent,
      channelId: channel.channelId,
    })
    const send = (text) =>
      refusal(
        member.client.conversation.submit(
          member.client.conversation.prepare(conversationId, text),
        ),
      )
    expect(
      failures,
      await send(prompt(run, STRESS.reply, step, " unbound")),
      "profile_required",
      "a turn in a team chat with no profile",
    )
    expect(
      failures,
      await refusal(member.client.team.setProfile(conversationId, theirs.profileId)),
      "profile_not_usable",
      "binding a team chat to another team's profile",
    )
    await group.bind(member, conversationId)
    const answered = prompt(run, STRESS.reply, step, " bound")
    expect(failures, await send(answered), "allowed", "a turn on the team's profile")
    const { view } = await settled(
      as(run, member),
      conversationId,
      new Set(),
      answered,
      "completed",
      failures,
    )
    if (failures.length) return

    const counted = (await admin.team.profiles(group.groupId)).profiles.find(
      (each) => each.profileId === ours.profileId,
    )
    if (counted?.boundConversations !== 1)
      failures.push(
        `the team's profile counts ${counted?.boundConversations} bound chats, not 1`,
      )
    const { revision: removing } = await admin.team.profiles()
    expect(
      failures,
      await refusal(admin.team.removeProfile(removing, ours.profileId)),
      "profile_in_use",
      "removing a profile a chat is bound to",
    )

    const connector = async (ownerId, name) => {
      const { revision } = await admin.team.connectors()
      const created = await admin.team.createConnector(revision, {
        ownerId,
        kind: "remote_mcp",
        name: `${base} ${name}`,
        url: `https://${name}.connector.invalid/mcp`,
      })
      made.connectors.push(created.connectorId)
      return created.connectorId
    }
    const teamConnector = await connector(group.groupId, "team")
    const foreignConnector = await connector(other.groupId, "foreign")
    const attach = async (connectorId) => {
      const { revision } = await member.client.team.profiles()
      return member.client.team.attachConnector(revision, ours.profileId, connectorId)
    }
    expect(
      failures,
      await refusal(attach(foreignConnector)),
      "connector_not_found",
      "attaching a connector of a team the member is not in",
    )
    expect(
      failures,
      await refusal(
        admin.team
          .profiles()
          .then(({ revision }) =>
            admin.team.attachConnector(revision, ours.profileId, foreignConnector),
          ),
      ),
      "connector_not_attachable",
      "an admin attaching another team's connector",
    )
    expect(
      failures,
      await refusal(attach(teamConnector)),
      "allowed",
      "attaching the team's connector",
    )
    const shown = (await member.client.team.connectors(group.groupId)).connectors.find(
      (each) => each.connectorId === teamConnector,
    )
    if (!shown?.attachedTo.includes(ours.profileId))
      failures.push("the team's connector does not list the profile it is attached to")
    const { revision: connectorRevision } = await admin.team.connectors()
    expect(
      failures,
      await refusal(admin.team.removeConnector(connectorRevision, teamConnector)),
      "connector_in_use",
      "removing an attached connector",
    )
    const { revision: detaching } = await member.client.team.profiles()
    await member.client.team.detachConnector(detaching, ours.profileId, teamConnector)

    const move = (suffix, to, profileId) =>
      refusal(
        member.client.channels.transfer({
          requestId: `${channel.channelId}-${suffix}`,
          channelId: channel.channelId,
          to,
          ...(profileId === undefined ? {} : { profileId }),
        }),
      )
    const toOrg = { kind: "group", id: root.id }
    expect(
      failures,
      await move("org", toOrg),
      "profile_not_usable",
      "moving the team's project to the organization on the team's profile",
    )
    expect(
      failures,
      await move("org-profile", toOrg, org.profileId),
      "allowed",
      "moving the team's project to the organization on the organization's profile",
    )
    const again = prompt(run, STRESS.reply, step, " org")
    expect(failures, await send(again), "allowed", "a turn after the move")
    await settled(
      as(run, member),
      conversationId,
      new Set(view?.messages.map((each) => each.executionId) ?? []),
      again,
      "completed",
      failures,
    )

    const { revision: groupsRevision } = await admin.groups.list()
    expect(
      failures,
      await refusal(admin.groups.delete(groupsRevision, other.groupId)),
      "group_owns_resources",
      "deleting a team that owns a profile",
    )
    expect(
      failures,
      await move("person", { kind: "person", id: member.principalId }),
      "allowed",
      "moving the project to its person",
    )
  } finally {
    for (const connectorId of made.connectors) {
      const { revision } = await admin.team.connectors()
      await admin.team.removeConnector(revision, connectorId).catch(() => {})
    }
    for (const profileId of made.profiles) {
      const { revision } = await admin.team.profiles()
      await admin.team.removeProfile(revision, profileId).catch(() => {})
    }
    for (const groupId of made.groups) {
      const { revision } = await admin.groups.list()
      await admin.groups.delete(revision, groupId).catch(() => {})
    }
    await group.close()
  }
}
