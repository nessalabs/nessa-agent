import { useCallback, useContext, useMemo } from "react"
import { Button } from "@nessa-ui/react/button"
import {
  PeoplePage,
  ReadFailure,
  listRefusalText,
  teamTree,
  useInvites,
  useTeamRead,
  type InviteSent,
} from "../../teams"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../workspace"
import { useNow } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { useLimitEditor, type LimitScope } from "../../usage"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { LimitsContext, TeamsContext } from "./teams-context"

function dispatchJoinOrganization() {
  window.dispatchEvent(new CustomEvent("nessa:join-organization"))
}

function LocalWorkspacePeople({ label }: { label: string }) {
  return (
    <div className="settings-local-workspace" data-local-workspace-people="">
      <p>
        {label} is a local workspace with no one else to add. Join an organization to work
        with teammates and invite people.
      </p>
      <Button
        variant="inverse"
        size="30"
        data-join-organization=""
        onClick={dispatchJoinOrganization}
      >
        Join an organization
      </Button>
    </div>
  )
}

export function PeopleTab() {
  const gateway = useContext(TeamsContext)
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const activeLabel = activeWorkspace?.activeLabel ?? "This Mac"
  if (activeWorkspace?.isLocal) {
    return <LocalWorkspacePeople label={activeLabel} />
  }
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect a gateway to view people.</p>
      </div>
    )
  return <People key={activeWorkspaceId} gateway={gateway} activeLabel={activeLabel} />
}

function People({
  gateway,
  activeLabel,
}: {
  gateway: TeamsGateway
  activeLabel: string
}) {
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

  if (invites.status === "unmanaged" && invites.reason === "local") {
    return <LocalWorkspacePeople label={activeLabel} />
  }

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
