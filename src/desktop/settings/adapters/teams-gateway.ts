import { personName } from "../../../conversation"
import {
  groupRefusal,
  personRefusal,
  refusalCode,
  type ClientGroups,
  ModelProviderName,
} from "@nessa/client/internal"
import { sendTeamChange } from "../../teams/model/team-page"
import type {
  InviteSent,
  KeyChange,
  ModelKeys,
  Invited,
  ProfileDraft,
  Team,
  TeamChange,
  TeamPerson,
  TeamProfiles,
} from "../../teams"
import type { Membership } from "../model/belonging"

export type TeamsCalls = Pick<ClientGroups, "account" | "organization">

/** The teams at one registry revision, the root first. */
export interface TeamsRead {
  readonly revision: number
  readonly teams: readonly Team[]
}

export interface TeamsGateway {
  list(): Promise<TeamsRead>
  /** One team's direct people, the caller marked. */
  people(teamId: string): Promise<readonly TeamPerson[]>
  create(
    revision: number,
    parentId: string,
    name: string,
  ): Promise<{ readonly id: string; readonly revision: number }>
  change(revision: number, teamId: string, change: TeamChange): Promise<number>
  profiles(teamId: string): Promise<TeamProfiles>
  saveProfile(revision: number, teamId: string, draft: ProfileDraft): Promise<number>
  removeProfile(revision: number, profileId: string): Promise<number>
  membership(): Promise<Membership>
  invited(after?: string): Promise<Invited>
  sendInvite(sent: InviteSent): Promise<void>
  modelKeys(teamId: string): Promise<ModelKeys>
  changeKey(revision: number, teamId: string, change: KeyChange): Promise<number>
}

function wireProvider(provider: string): ModelProviderName {
  const known: readonly string[] = Object.values(ModelProviderName)
  if (!known.includes(provider)) throw new Error(`No model provider ${provider}`)
  return provider as ModelProviderName
}

async function membershipOf(
  organization: TeamsCalls["organization"],
): Promise<Exclude<Membership, "withheld">> {
  const { managed, source } = await organization.getMembershipSource()
  if (managed) return "gateway"
  return source ? "provider" : "nobody"
}

export function teamsGateway({
  connected,
  newId,
}: {
  connected: () => Promise<TeamsCalls>
  newId: () => string
}): TeamsGateway {
  return {
    async list() {
      const { organization } = await connected()
      const { revision, items: listed } = await organization.listGroups()
      return {
        revision,
        teams: listed.map(({ groupId: id, parentId, name, memberCount }) => ({
          groupId: id,
          parentId,
          name,
          memberCount,
        })),
      }
    },
    async people(teamId) {
      const { organization } = await connected()
      const [{ revision, items: members }, reaching] = await Promise.all([
        organization.listGroupMembers({ groupId: teamId }),
        organization
          .listOwnerPeople({ owner: { kind: "group", id: teamId } })
          .catch(() => undefined),
      ])
      const you = reaching?.items.find((person) => person.you)?.principalId
      return members.map(({ principalId, membershipId, displayName, role }) => ({
        principalId,
        membershipId,
        name: personName({ displayName }),
        ...(displayName ? { displayName } : {}),
        admin: role === "admin",
        ...(principalId === you ? { you: true } : {}),
        revision,
      }))
    },
    async create(revision, parentId, name) {
      const { organization } = await connected()
      const made = await organization.createGroup({
        ifRevision: revision,
        parentId,
        name,
      })
      return { id: made.groupId, revision: made.revision }
    },
    async change(revision, teamId, change) {
      const { organization } = await connected()
      const left = async (answer: Promise<{ revision: number }>) =>
        (await answer).revision
      return sendTeamChange(
        {
          rename: (at, groupId, name) =>
            left(organization.renameGroup({ ifRevision: at, groupId, name })),
          move: (at, groupId, parentId) =>
            left(organization.moveGroup({ ifRevision: at, groupId, parentId })),
          delete: (at, groupId) =>
            left(organization.deleteGroup({ ifRevision: at, groupId })),
          addMember: (at, groupId, membershipId) =>
            left(organization.addGroupMember({ ifRevision: at, groupId, membershipId })),
          removeMember: (at, groupId, membershipId) =>
            left(
              organization.removeGroupMember({ ifRevision: at, groupId, membershipId }),
            ),
          renamePerson: (at, principalId, displayName) =>
            left(organization.renamePerson({ ifRevision: at, principalId, displayName })),
        },
        revision,
        teamId,
        change,
        (error) => groupRefusal(error) ?? personRefusal(error),
      )
    },
    async profiles(teamId) {
      const { organization } = await connected()
      const {
        revision,
        items: profiles,
        models = [],
      } = await organization.listAgentProfiles({ ownerId: teamId })
      return {
        revision,
        models: models.map(({ agent, modelId, displayName }) => ({
          agent,
          modelId,
          displayName,
        })),
        profiles: profiles
          .filter((profile) => profile.ownerId === teamId)
          .map((profile) => ({
            id: profile.profileId,
            name: profile.name,
            agent: profile.agent,
            model: profile.model,
            access: profile.approvalMode,
            bound: profile.boundSessions,
          })),
      }
    },
    async saveProfile(revision, teamId, draft) {
      const { organization } = await connected()
      const saved = await organization.saveAgentProfile({
        ifRevision: revision,
        ...(draft.id ? { profileId: draft.id } : {}),
        ownerId: teamId,
        name: draft.name,
        agent: draft.agent as Parameters<
          ClientGroups["organization"]["saveAgentProfile"]
        >[0]["agent"],
        model: draft.model,
        approvalMode: draft.access,
      })
      return saved.revision
    },
    async removeProfile(revision, profileId) {
      const { organization } = await connected()
      return (await organization.deleteAgentProfile({ ifRevision: revision, profileId }))
        .revision
    },
    async membership() {
      const { organization } = await connected()
      try {
        return await membershipOf(organization)
      } catch (error) {
        if (refusalCode(error) === "not_allowed") return "withheld"
        throw error
      }
    },
    async invited(after) {
      const { organization } = await connected()
      const membership = await membershipOf(organization)
      if (membership !== "gateway")
        return {
          managed: false,
          reason: membership === "provider" ? "provider" : "local",
        }
      const read = await organization.listInvites(after === undefined ? {} : { after })
      const invites = read.items.map(
        ({ inviteId, email, role, displayName, expiresAtSeconds: expiresAt }) => ({
          id: inviteId,
          email,
          role,
          ...(displayName ? { name: displayName } : {}),
          ...(expiresAt === undefined ? {} : { expiresAt }),
        }),
      )
      return {
        managed: true,
        invites,
        ...(read.next === undefined
          ? { whole: true as const }
          : { whole: false as const, next: read.next }),
      }
    },
    async sendInvite(sent) {
      const { organization } = await connected()
      if (sent.kind === "withdraw") {
        await organization.revokeInvite({ inviteId: sent.id })
        return
      }
      const { email, role, name } = sent.invite
      await organization.createInvite({
        email,
        role,
        ...(name === undefined ? {} : { displayName: name }),
      })
    },
    async modelKeys(teamId) {
      const {
        revision,
        items: keys,
        fallsBackToOrganization,
      } = await (await connected()).account.listModelKeys({ groupId: teamId })
      return { revision, keys, fallsBackToOrganization }
    },
    async changeKey(revision, teamId, change) {
      const { account } = await connected()
      const provider = wireProvider(change.provider)
      const once = { requestId: newId() }
      const asked = { ifRevision: revision, groupId: teamId, provider }
      const saved =
        change.kind === "set"
          ? await account.setModelKey({ ...asked, apiKey: change.key }, once)
          : await account.deleteModelKey(asked, once)
      return saved.revision
    },
  }
}
