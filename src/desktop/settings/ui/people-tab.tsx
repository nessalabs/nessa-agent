import { useCallback, useContext, useMemo } from "react"
import { Button } from "@nessa-ui/react/button"
import {
  PeoplePage,
  PersonMark,
  ReadFailure,
  listRefusalText,
  teamTree,
  useAnsweredTeamRead,
  useInvites,
  useTeamRead,
  type InviteSent,
} from "../../teams"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../workspace"
import { useNow } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { useLimitEditor, type LimitScope } from "../../usage"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { scopeName } from "../model/scope-name"
import { BelongingContext } from "./belonging-context"
import { SettingsHeaderAction } from "./settings-controls"
import { LimitsContext, TeamsContext } from "./teams-context"

function dispatchJoinOrganization() {
  desktopEventBus.emit("join-organization")
}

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

function OnlyYou({ gateway }: { gateway: TeamsGateway }) {
  const { list, people } = useOrganizationPeople(gateway)
  const failed = [list, people].find((read) => read.kind === "failed")
  return (
    <div className="settings-teams teams-page" data-people-alone="">
      <SettingsHeaderAction>
        <Button
          variant="inverse"
          size="30"
          data-join-organization=""
          onClick={dispatchJoinOrganization}
        >
          Join an organization
        </Button>
      </SettingsHeaderAction>
      <div className="teams-card">
        {failed?.kind === "failed" ? (
          <ReadFailure text="People couldn’t be read." retry={failed.retry} />
        ) : people.kind === "read" && people.value.length > 0 ? (
          people.value.map((person) => (
            <div key={person.principalId} className="teams-item">
              <PersonMark id={person.principalId} name={person.name} />
              <span className="teams-row-text">
                <span className="teams-row-name">
                  {person.name}
                  {person.you ? <span className="teams-quiet"> (you)</span> : null}
                </span>
              </span>
            </div>
          ))
        ) : (
          <p className="teams-empty" role="status">
            {"\u00a0"}
          </p>
        )}
      </div>
    </div>
  )
}

export function PeopleTab() {
  const gateway = useContext(TeamsContext)
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const { belonging } = useContext(BelongingContext)
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect a gateway to view people.</p>
      </div>
    )
  const Shown = belonging === "alone" ? OnlyYou : People
  return <Shown key={activeWorkspaceId} gateway={gateway} />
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
