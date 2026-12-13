import { useCallback, useContext, useMemo } from "react"
import {
  PeoplePage,
  ReadFailure,
  listRefusalText,
  teamTree,
  useInvites,
  useTeamRead,
  type InviteSent,
} from "../../teams"
import { useNow } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { useLimitEditor, type LimitScope } from "../../usage"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { LimitsContext, TeamsContext } from "./teams-context"

export function PeopleTab() {
  const gateway = useContext(TeamsContext)
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect to a gateway to see people.</p>
      </div>
    )
  return <People gateway={gateway} />
}

function People({ gateway }: { gateway: TeamsGateway }) {
  const [list] = useTeamRead(
    useCallback(() => gateway.list(), [gateway]),
    "teams",
  )
  const listed = list.kind === "read" ? list.value : undefined
  const tree = useMemo(() => (listed ? teamTree(listed.teams) : undefined), [listed])
  const rootId = tree?.root.id
  const [people] = useTeamRead(
    useCallback(
      () => (rootId ? gateway.people(rootId) : Promise.resolve([])),
      [gateway, rootId],
    ),
    rootId ?? "",
  )
  const readInvites = useCallback((after?: string) => gateway.invited(after), [gateway])
  const sendInvite = useCallback(
    (sent: InviteSent) => gateway.sendInvite(sent),
    [gateway],
  )
  const now = Math.floor(useNow(60_000) / 1000)
  const invites = useInvites({ read: readInvites, send: sendInvite, now })

  const limits = useContext(LimitsContext)
  const limitNameOf = useCallback(
    (scope: LimitScope): string => {
      if (scope.kind === "organization") return tree?.root.name ?? ""
      if (scope.kind === "team") return tree?.byId.get(scope.id)?.name ?? scope.id
      if (people.kind !== "read") return scope.id
      return people.value.find((each) => each.principalId === scope.id)?.name ?? scope.id
    },
    [tree, people],
  )
  const limitEditor = useLimitEditor({
    limits: limits.limits,
    nameOf: limitNameOf,
    onChange: limits.change,
  })

  if (list.kind === "failed")
    return <ReadFailure text={listRefusalText(list.error)} retry={list.retry} />
  if (!listed || !tree) return <p className="settings-empty-line" role="status" />

  return (
    <div className="settings-teams" data-settings-people="">
      <PeoplePage
        people={people}
        invites={invites}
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
