/**
 * The organization's teams, for Settings › Teams: `client.groups` read into
 * the teams model's words. Every change names the revision Settings last
 * read, and every refusal is passed on as the client raised it, so the page
 * shows the gateway's reason (`teams/ui/refusal-text.ts`) and reads again.
 * Nothing here decides whether a change is allowed.
 */
import type { ProfileDraft as WireProfileDraft } from "@nessa/client"
import { personName } from "../../../conversation"
import {
  groupRefusal,
  personRefusal,
  type ChannelApi,
  type GroupApi,
  type ModelAccountApi,
  type PeopleApi,
  type TeamApi,
} from "@nessa/client"
import {
  sendTeamChange,
  type InviteSent,
  type KeyChange,
  type ModelKeys,
  type Invited,
  type ProfileDraft,
  type Team,
  type TeamChange,
  type TeamPerson,
  type TeamProfiles,
} from "../../teams"

/** What Settings asks of the window's gateway client. */
export interface TeamsClient {
  readonly groups: GroupApi
  readonly people: PeopleApi
  readonly channels: Partial<Pick<ChannelApi, "ownerPeople">>
  readonly team?: TeamApi
  readonly modelAccounts?: ModelAccountApi
}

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
  invited(): Promise<Invited>
  sendInvite(sent: InviteSent): Promise<void>
  modelKeys(teamId: string, rootId: string): Promise<ModelKeys>
  changeKey(revision: number, teamId: string, change: KeyChange): Promise<number>
}

const INVITE_PAGES = 16
const KEY_READS = 3

async function modelAccountApi(connected: () => Promise<TeamsClient>) {
  const { modelAccounts } = await connected()
  if (!modelAccounts) throw new Error("This gateway has no model accounts")
  return modelAccounts
}

async function teamApi(connected: () => Promise<TeamsClient>) {
  const { team } = await connected()
  if (!team) throw new Error("This gateway has no team profiles")
  return team
}

export function teamsGateway({
  connected,
  newId,
}: {
  connected: () => Promise<TeamsClient>
  newId: () => string
}): TeamsGateway {
  return {
    async list() {
      const { groups } = await connected()
      const { revision, groups: listed } = await groups.list()
      return {
        revision,
        teams: listed.map(({ id, parentId, name, memberCount }) => ({
          id,
          parentId,
          name,
          memberCount,
        })),
      }
    },
    async people(teamId) {
      const client = await connected()
      const [{ revision, members }, reaching] = await Promise.all([
        client.groups.members(teamId),
        client.channels
          .ownerPeople?.({ kind: "group", id: teamId })
          .catch(() => undefined),
      ])
      const you = reaching?.people.find((person) => person.you)?.principalId
      return members.map(({ principalId, membershipId, displayName }) => ({
        principalId,
        membershipId,
        name: personName({ displayName }),
        ...(displayName ? { displayName } : {}),
        ...(principalId === you ? { you: true } : {}),
        revision,
      }))
    },
    async create(revision, parentId, name) {
      const { groups } = await connected()
      const made = await groups.create(revision, parentId, name)
      return { id: made.groupId, revision: made.revision }
    },
    async change(revision, teamId, change) {
      const { groups, people } = await connected()
      const left = async (answer: Promise<{ revision: number }>) =>
        (await answer).revision
      return sendTeamChange(
        {
          rename: (at, id, name) => left(groups.rename(at, id, name)),
          move: (at, id, parentId) => left(groups.move(at, id, parentId)),
          delete: (at, id) => left(groups.delete(at, id)),
          addMember: (at, id, membershipId) =>
            left(groups.addMember(at, id, membershipId)),
          removeMember: (at, id, membershipId) =>
            left(groups.removeMember(at, id, membershipId)),
          renamePerson: (at, principalId, name) =>
            left(people.rename(at, principalId, name)),
        },
        revision,
        teamId,
        change,
        (error) => groupRefusal(error) ?? personRefusal(error),
      )
    },
    async profiles(teamId) {
      const team = await teamApi(connected)
      const { revision, profiles } = await team.profiles(teamId)
      return {
        revision,
        profiles: profiles
          .filter((profile) => profile.ownerId === teamId)
          .map((profile) => ({
            id: profile.profileId,
            name: profile.name,
            agent: profile.agent,
            model: profile.model,
            access: profile.approvalMode,
            bound: profile.boundConversations,
          })),
      }
    },
    async saveProfile(revision, teamId, draft) {
      const team = await teamApi(connected)
      const saved = await team.saveProfile(revision, {
        ...(draft.id ? { profileId: draft.id } : {}),
        ownerId: teamId,
        name: draft.name,
        agent: draft.agent as WireProfileDraft["agent"],
        model: draft.model,
        approvalMode: draft.access,
      })
      return saved.revision
    },
    async removeProfile(revision, profileId) {
      const team = await teamApi(connected)
      return (await team.removeProfile(revision, profileId)).revision
    },
    async invited() {
      const { people } = await connected()
      const { managed, source } = await people.membership()
      if (!managed) return { managed: false }
      const invites = []
      let after: string | undefined
      let whole = false
      for (let page = 0; page < INVITE_PAGES && !whole; page++) {
        const read = await people.invites(after)
        invites.push(...read.invites)
        after = read.next
        whole = after === undefined
      }
      return {
        managed: true,
        keeper: source === "listing" ? "provider" : "gateway",
        whole,
        invites: invites.map(({ inviteId, email, role, displayName, expiresAt }) => ({
          id: inviteId,
          email,
          role,
          ...(displayName ? { name: displayName } : {}),
          ...(expiresAt === undefined ? {} : { expiresAt }),
        })),
      }
    },
    async sendInvite(sent) {
      const { people } = await connected()
      if (sent.kind === "withdraw") return people.withdrawInvite(sent.id)
      const { email, role, name } = sent.invite
      await people.invite(email, role, name)
    },
    async modelKeys(teamId, rootId) {
      const accounts = await modelAccountApi(connected)
      const both = () =>
        Promise.all([
          accounts.get(teamId),
          teamId === rootId ? undefined : accounts.get(rootId),
        ])
      let [team, root] = await both()
      for (let tries = 1; root && root.revision !== team.revision; tries++) {
        if (tries === KEY_READS) throw new Error("Model keys kept changing")
        ;[team, root] = await both()
      }
      return {
        revision: team.revision,
        keys: team.keys,
        ...(root ? { organizationKeys: root.keys } : {}),
      }
    },
    async changeKey(revision, teamId, change) {
      const accounts = await modelAccountApi(connected)
      const requestId = newId()
      const saved =
        change.kind === "set"
          ? await accounts.setKey(
              requestId,
              revision,
              teamId,
              change.provider,
              change.key,
            )
          : await accounts.clearKey(requestId, revision, teamId, change.provider)
      return saved.revision
    },
  }
}
