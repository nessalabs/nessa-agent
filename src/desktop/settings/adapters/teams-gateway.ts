/**
 * The organization's teams, for Settings › Teams: `client.groups` read into
 * the teams model's words. Every change names the revision Settings last
 * read, and every refusal is passed on as the client raised it, so the page
 * shows the gateway's reason (`teams/ui/refusal-text.ts`) and reads again.
 * Nothing here decides whether a change is allowed.
 */
import type { ChannelApi, GroupApi } from "@nessa/client"
import type { Team, TeamChange, TeamPerson } from "../../teams"

/** What Settings asks of the window's gateway client. */
export interface TeamsClient {
  readonly groups: GroupApi
  readonly channels: Partial<Pick<ChannelApi, "ownerChoices">>
}

/** The teams at one registry revision, the root first. */
export interface TeamsRead {
  readonly revision: number
  readonly teams: readonly Team[]
}

export interface TeamsGateway {
  list(): Promise<TeamsRead>
  /** One team's direct people; the caller is named "You". */
  people(teamId: string): Promise<readonly TeamPerson[]>
  /** Makes a team under `parentId`; answers its id. */
  create(revision: number, parentId: string, name: string): Promise<string>
  change(revision: number, teamId: string, change: TeamChange): Promise<void>
}

export function teamsGateway({
  connected,
}: {
  connected: () => Promise<TeamsClient>
}): TeamsGateway {
  return {
    async list() {
      const { groups, channels } = await connected()
      const [{ revision, groups: listed }, choices] = await Promise.all([
        groups.list(),
        channels.ownerChoices?.(),
      ])
      // The organization's own team counts everyone in it, as the gateway
      // counts who reaches it; nobody is put in it directly.
      const everyone = choices?.owners.find(
        (choice) => choice.owner.kind === "group" && choice.owner.id === listed[0]?.id,
      )?.people
      return {
        revision,
        teams: listed.map(({ id, parentId, name, memberCount }) => ({
          id,
          parentId,
          name,
          memberCount:
            parentId === null && everyone !== undefined ? everyone : memberCount,
        })),
      }
    },
    async people(teamId) {
      const client = await connected()
      const [{ members }, { owners }] = await Promise.all([
        client.groups.members(teamId),
        client.channels.ownerChoices?.() ?? { owners: [] },
      ])
      // The first owner the gateway lists is always the caller.
      const you = owners[0]?.owner.id
      return members.map(({ principalId, membershipId }) => ({
        principalId,
        membershipId,
        name: principalId === you ? "You" : principalId,
      }))
    },
    async create(revision, parentId, name) {
      const { groups } = await connected()
      return (await groups.create(revision, parentId, name)).groupId
    },
    async change(revision, teamId, change) {
      const { groups } = await connected()
      switch (change.kind) {
        case "rename":
          await groups.rename(revision, teamId, change.name)
          return
        case "move":
          await groups.move(revision, teamId, change.parentId)
          return
        case "delete":
          await groups.delete(revision, teamId)
          return
      }
    },
  }
}
