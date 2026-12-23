import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story } from "../../src/index.ts"
import { withOpenAiProbe } from "../fake-model-probe.ts"
import { refusalCode, replyTurn, setupTeamWithMembers } from "../group-turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "TPROF-004",
    scenario: "read-policy",
    needs: ["world.local", "people.many", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        member: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    await withOpenAiProbe(world, async () => {
      const admin = await people.owner.client()
      const member = await people.member.client()
      const base = `tp-${seed}`
      const team = await setupTeamWithMembers({
        admin,
        members: [people.member],
        agent: agents.codex,
        name: base,
        seed,
      })

      const listedGroups = await admin.calls.organization.listGroups()
      const other = await admin.calls.organization.createGroup({
        revision: listedGroups.revision,
        parentId: team.rootId,
        name: `${base} other`,
      })

      const { profiles } = await admin.calls.organization.listAgentProfiles({
        ownerId: team.groupId,
      })
      const ours = profiles.find((each) => each.profileId === team.profileId)
      assert.ok(ours, "the team's profile is listed for the team")

      const save = async (
        client: typeof admin,
        draft: Omit<
          Parameters<typeof admin.calls.organization.saveAgentProfile>[0],
          "revision"
        >,
      ) => {
        const { revision } = await client.calls.organization.listAgentProfiles()
        return client.calls.organization.saveAgentProfile({ revision, ...draft })
      }

      const theirs = await save(admin, {
        ownerId: other.groupId,
        name: `${base} theirs`,
        agent: ours.agent,
        model: ours.model,
      })
      const org = await save(admin, {
        ownerId: team.rootId,
        name: `${base} org`,
        agent: ours.agent,
        model: ours.model,
      })

      type Draft = Omit<
        Parameters<typeof admin.calls.organization.saveAgentProfile>[0],
        "revision"
      >

      assert.equal(
        await refusalCode(
          save(admin, {
            ownerId: team.groupId,
            name: `${base} opencode`,
            agent: "opencode",
            model: ours.model,
          } as unknown as Draft),
        ),
        "profile_agent_unsupported",
        "a profile on OpenCode is refused profile_agent_unsupported",
      )

      assert.equal(
        await refusalCode(
          save(admin, {
            ownerId: team.groupId,
            name: `${base} unknown`,
            agent: ours.agent,
            model: `${base}-no-such-model`,
          }),
        ),
        "profile_model_unknown",
        "a profile on an unknown model is refused profile_model_unknown",
      )

      assert.equal(
        await refusalCode(
          save(member, {
            profileId: ours.profileId,
            ownerId: team.groupId,
            name: `${base} renamed`,
            agent: ours.agent,
            model: ours.model,
            approvalMode: ours.approvalMode,
          }),
        ),
        "allowed",
        "a member can rename their team's profile",
      )

      assert.equal(
        await refusalCode(
          save(member, {
            profileId: org.profileId,
            ownerId: team.rootId,
            name: `${base} org renamed`,
            agent: ours.agent,
            model: ours.model,
            approvalMode: ours.approvalMode,
          }),
        ),
        "profile_forbidden",
        "a member cannot change the organization's profile",
      )

      assert.equal(
        await refusalCode(
          save(member, {
            profileId: ours.profileId,
            ownerId: team.groupId,
            name: `${base} renamed again`,
            agent: ours.agent,
            model: ours.model,
          } as unknown as Draft),
        ),
        "invalid_request",
        "an edit that omits approvalMode is refused invalid_request",
      )

      const memberSees = (
        await member.calls.organization.listAgentProfiles()
      ).profiles.map((each) => each.profileId)
      assert.ok(
        !memberSees.includes(theirs.profileId),
        "a member does not list another team's profile",
      )
      assert.ok(
        memberSees.includes(org.profileId),
        "a member lists the organization's profile",
      )

      const channel = (
        await member.calls.projects.create(
          {
            name: `${base} channel`,
            agent: agents.codex.kind,
            model: team.model,
            coordinator: false,
            owner: team.owner,
          },
          { requestId: `${base}-channel` },
        )
      ).channel
      const conversationId = randomUUID()
      await newChat(member, {
        conversationId,
        agent: agents.codex.kind,
        channelId: channel.channelId,
      })

      assert.equal(
        await refusalCode(sendText(member, conversationId, `unbound turn ${seed}`)),
        "profile_required",
        "a turn in a team chat with no profile is refused profile_required",
      )

      assert.equal(
        await refusalCode(
          member.calls.sessions.setProfile({
            conversationId,
            profileId: theirs.profileId,
          }),
        ),
        "profile_not_usable",
        "binding a team chat to another team's profile is refused profile_not_usable",
      )

      await member.calls.sessions.setProfile({
        conversationId,
        profileId: ours.profileId,
      })
      await replyTurn({
        client: member,
        agent: agents.codex,
        conversationId,
        prompt: `bound turn ${seed}`,
        reply: `bound reply ${seed}`,
        abort,
      })

      const counted = (
        await admin.calls.organization.listAgentProfiles({ ownerId: team.groupId })
      ).profiles.find((each) => each.profileId === ours.profileId)
      assert.equal(
        counted?.boundConversations,
        1,
        "the team's profile counts 1 bound conversation",
      )

      const { revision: removing } = await admin.calls.organization.listAgentProfiles()
      assert.equal(
        await refusalCode(
          admin.calls.organization.deleteAgentProfile({
            revision: removing,
            profileId: ours.profileId,
          }),
        ),
        "profile_in_use",
        "removing a bound profile is refused profile_in_use",
      )

      const createConnector = async (ownerId: string, name: string) => {
        const { revision } = await admin.calls.organization.listConnectors()
        const created = await admin.calls.organization.createConnector({
          revision,
          ownerId,
          kind: "remote_mcp",
          name: `${base} ${name}`,
          url: `https://${name}.connector.invalid/mcp`,
        })
        return created.connectorId
      }

      const teamConnector = await createConnector(team.groupId, "team")
      const foreignConnector = await createConnector(other.groupId, "foreign")

      const attachAsMember = async (connectorId: string) => {
        const { revision } = await member.calls.organization.listAgentProfiles()
        return member.calls.organization.addAgentProfileConnector({
          revision,
          profileId: ours.profileId,
          connectorId,
        })
      }

      assert.equal(
        await refusalCode(attachAsMember(foreignConnector)),
        "connector_not_found",
        "attaching a connector of a team the member is not in is refused connector_not_found",
      )

      const { revision: adminAttachRev } =
        await admin.calls.organization.listAgentProfiles()
      assert.equal(
        await refusalCode(
          admin.calls.organization.addAgentProfileConnector({
            revision: adminAttachRev,
            profileId: ours.profileId,
            connectorId: foreignConnector,
          }),
        ),
        "connector_not_attachable",
        "an admin attaching another team's connector is refused connector_not_attachable",
      )

      assert.equal(
        await refusalCode(attachAsMember(teamConnector)),
        "allowed",
        "attaching the team's own connector succeeds",
      )

      const shown = (
        await member.calls.organization.listConnectors({ ownerId: team.groupId })
      ).connectors.find((each) => each.connectorId === teamConnector)
      assert.ok(
        shown?.attachedTo.includes(ours.profileId),
        "the team's connector lists the profile it is attached to",
      )

      const { revision: connectorRevision } =
        await admin.calls.organization.listConnectors()
      assert.equal(
        await refusalCode(
          admin.calls.organization.deleteConnector({
            revision: connectorRevision,
            connectorId: teamConnector,
          }),
        ),
        "connector_in_use",
        "removing an attached connector is refused connector_in_use",
      )

      const { revision: detaching } = await member.calls.organization.listAgentProfiles()
      await member.calls.organization.removeAgentProfileConnector({
        revision: detaching,
        profileId: ours.profileId,
        connectorId: teamConnector,
      })

      const move = (
        suffix: string,
        to: { readonly kind: "group" | "person"; readonly id: string },
        profileId?: string,
      ) =>
        refusalCode(
          member.calls.organization.setOwner(
            {
              channelId: channel.channelId,
              to,
              ...(profileId === undefined ? {} : { profileId }),
            },
            { requestId: `${channel.channelId}-${suffix}` },
          ),
        )

      const toOrg = { kind: "group" as const, id: team.rootId }
      assert.equal(
        await move("org", toOrg),
        "profile_not_usable",
        "moving the team's project to the organization on the team's profile is refused",
      )
      assert.equal(
        await move("org-profile", toOrg, org.profileId),
        "allowed",
        "moving the team's project to the organization on the org's profile succeeds",
      )

      await replyTurn({
        client: member,
        agent: agents.codex,
        conversationId,
        prompt: `org turn ${seed}`,
        reply: `org reply ${seed}`,
        abort,
      })

      const { revision: groupsRevision } = await admin.calls.organization.listGroups()
      assert.equal(
        await refusalCode(
          admin.calls.organization.deleteGroup({
            revision: groupsRevision,
            groupId: other.groupId,
          }),
        ),
        "group_owns_resources",
        "deleting a team that owns a profile is refused group_owns_resources",
      )

      assert.equal(
        await move("person", { kind: "person", id: people.member.principalId }),
        "allowed",
        "moving the project to its member succeeds",
      )
    })
  },
)
