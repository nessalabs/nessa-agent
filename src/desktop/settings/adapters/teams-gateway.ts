/**
 * The organization's teams, for Settings › Teams: `client.groups` read into
 * the teams model's words. Every change names the revision Settings last
 * read, and every refusal is passed on as the client raised it, so the page
 * shows the gateway's reason (`teams/ui/refusal-text.ts`) and reads again.
 * Nothing here decides whether a change is allowed.
 */
import { personName } from "../../../conversation"
import {
  groupRefusal,
  personRefusal,
  type ChannelApi,
  type GroupApi,
  type PeopleApi,
} from "@nessa/client"
import { sendTeamChange, type Team, type TeamChange, type TeamPerson } from "../../teams"

/** What Settings asks of the window's gateway client. */
export interface TeamsClient {
  readonly groups: GroupApi
  readonly people: PeopleApi
  readonly channels: Partial<Pick<ChannelApi, "ownerPeople">>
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
}

export function teamsGateway({
  connected,
}: {
  connected: () => Promise<TeamsClient>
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
  }
}
