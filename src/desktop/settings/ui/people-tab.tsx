import { useCallback, useContext, useMemo } from "react"
import {
  PeoplePage,
  ReadFailure,
  listRefusalText,
  teamTree,
  useAnsweredTeamRead,
  useInvites,
  useTeamRead,
  type InviteSent,
} from "../../teams"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../workspace"
import { useNow } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { useLimitEditor, type LimitScope } from "../../usage"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { scopeName } from "../model/scope-name"
import { SettingsHeaderAction } from "./settings-controls"
import { LimitsContext, TeamsContext } from "./teams-context"

function useOrganizationPeople(gateway: TeamsGateway) {
  const [list] = useTeamRead(
    useCallback(() => gateway.list(), [gateway]),
    "teams",
  )
  const listed = list.kind === "read" ? list.value : undefined
  const tree = useMemo(() => (listed ? teamTree(listed.teams) : undefined), [listed])
  const rootId = tree?.root.groupId
  const [people, , peopleAnswered] = useAnsweredTeamRead(
    useCallback(
      () => (rootId ? gateway.people(rootId) : Promise.resolve([])),
      [gateway, rootId],
    ),
    rootId ?? "",
  )
  return { list, tree, people, peopleAnswered }
}

export function PeopleTab() {
  const gateway = useContext(TeamsContext)
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect a gateway to view people.</p>
      </div>
    )
  return <People key={activeWorkspaceId} gateway={gateway} />
}

function People({ gateway }: { gateway: TeamsGateway }) {
  const { list, tree, people, peopleAnswered } = useOrganizationPeople(gateway)
  const readInvites = useCallback((after?: string) => gateway.invited(after), [gateway])
  const sendInvite = useCallback(
    (sent: InviteSent) => gateway.sendInvite(sent),
    [gateway],
  )
  const now = Math.floor(useNow(60_000) / 1000)
  const invites = useInvites({ read: readInvites, send: sendInvite, now })

  const limits = useContext(LimitsContext)
  const limitNameOf = useCallback(
    (scope: LimitScope): string =>
      scopeName(scope, {
        tree,
        people: people.kind === "read" ? people.value : undefined,
      }),
    [tree, people],
  )
  const limitEditor = useLimitEditor({
    limits: limits.limits,
    nameOf: limitNameOf,
    onChange: limits.change,
  })

  if (list.kind === "failed")
    return <ReadFailure text={listRefusalText(list.error)} retry={list.retry} />
  if (list.kind !== "read" || !tree)
    return <p className="settings-empty-line" role="status" />

  return (
    <div className="settings-teams" data-settings-people="">
      <PeoplePage
        people={people}
        invites={invites}
        placeAction={(action) => <SettingsHeaderAction>{action}</SettingsHeaderAction>}
        onChange={async (change) => {
          try {
            await gateway.change(list.value.revision, tree.root.groupId, change)
          } finally {
            await peopleAnswered()
          }
        }}
        {...(limits.known
          ? {
              onPersonLimit: (person, anchor) =>
                limitEditor.open({ kind: "person", id: person.principalId }, anchor),
            }
          : {})}
      />
      {limitEditor.element}
    </div>
  )
}
