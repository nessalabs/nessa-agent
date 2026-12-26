import { useCallback, useContext, useMemo, useState } from "react"
import { useNow } from "../../../clock"
import { teamTree, useTeamRead, type Shown } from "../../teams"
import {
  UsageView,
  byCost,
  daysOf,
  forbidden,
  usageRefusalText,
  usageWindow,
  useLimitEditor,
  type LimitScope,
  type UsageGrouping,
  type UsageSummary,
  type UsageViewRow,
  type UsageViewSummary,
  type UsageWindowId,
} from "../../usage"
import { DesktopIcon } from "../../ui/icons"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../workspace"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { BelongingContext } from "./belonging-context"
import { LimitsContext, TeamsContext, UsageContext } from "./teams-context"
import { recoverable } from "./use-limits"

const minute = 60_000

export function UsageTab() {
  const usage = useContext(UsageContext)
  const teams = useContext(TeamsContext)
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  if (!usage || !teams)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect a gateway to view usage.</p>
      </div>
    )
  return <Usage key={activeWorkspaceId} usage={usage} teams={teams} />
}

function Usage({ usage, teams }: { usage: UsageGateway; teams: TeamsGateway }) {
  const now = useNow(minute)
  const [windowId, setWindowId] = useState<UsageWindowId>("month")
  const [grouping, setGrouping] = useState<UsageGrouping>("team")
  const [teamId, setTeamId] = useState<string | undefined>()
  const { from, to } = usageWindow(windowId, now)
  const today = usageWindow("today", now).from

  const [list] = useTeamRead(
    useCallback(() => teams.list(), [teams]),
    "teams",
  )
  const tree = useMemo(
    () => (list.kind === "read" ? teamTree(list.value.teams) : undefined),
    [list],
  )
  const rootId = tree?.root.groupId
  const [everyone] = useTeamRead(
    useMemo(() => (rootId ? () => teams.people(rootId) : undefined), [teams, rootId]),
    rootId ?? "",
  )
  const [summary] = useTeamRead(
    useCallback(
      () => usage.summary({ from, to }, grouping, teamId),
      [usage, from, to, grouping, teamId],
    ),
    `${from}:${to}:${grouping}:${teamId ?? ""}`,
  )
  const [days] = useTeamRead(
    useMemo(
      () =>
        windowId === "today"
          ? undefined
          : () => usage.days(daysOf({ from, to }), today, teamId),
      [usage, windowId, from, to, today, teamId],
    ),
    windowId === "today" ? "" : `${from}:${to}:${today}:${teamId ?? ""}`,
  )
  const limits = useContext(LimitsContext)
  const { belonging } = useContext(BelongingContext)

  const people = everyone.kind === "read" ? everyone.value : undefined
  const nameOf = useCallback(
    (scope: LimitScope): string => {
      if (scope.kind === "organization") return tree?.root.name ?? ""
      if (scope.kind === "team") return tree?.byId.get(scope.id)?.name ?? scope.id
      return people?.find((each) => each.principalId === scope.id)?.name ?? scope.id
    },
    [tree, people],
  )
  const editor = useLimitEditor({
    limits: limits.limits,
    nameOf,
    onChange: limits.change,
  })

  const shown = useMemo((): Shown<UsageViewSummary> => {
    if (summary.kind !== "read") return summary
    return { kind: "read", value: viewOf(summary.value, nameOf, rootId, people) }
  }, [summary, nameOf, rootId, people])

  const refused = [limits.read, summary].find(
    (read) => read.kind === "failed" && forbidden(read.error),
  )
  if (refused?.kind === "failed")
    return (
      <p className="settings-nothing" role="status" data-usage-refused="">
        {usageRefusalText(refused.error)}
      </p>
    )

  const team = teamId === undefined ? undefined : tree?.byId.get(teamId)
  const scope: LimitScope =
    team && team.groupId !== rootId
      ? { kind: "team", id: team.groupId }
      : { kind: "organization" }
  return (
    <>
      <UsageView
        window={windowId}
        onWindow={setWindowId}
        grouped={belonging !== "alone"}
        grouping={grouping}
        onGrouping={setGrouping}
        team={team ? { id: team.groupId, name: team.name } : undefined}
        onOpenTeam={setTeamId}
        scope={scope}
        today={today}
        summary={shown}
        days={days}
        limits={limits.known ? limits.limits : undefined}
        busy={editor.sending}
        failure={recoverable([
          ["usage", summary],
          ["limits", limits.read],
          ["usage", days],
          ["usage", list],
          ["usage", everyone],
        ])}
        onLimit={editor.open}
      />
      {editor.element}
    </>
  )
}

function viewOf(
  summary: UsageSummary,
  nameOf: (scope: LimitScope) => string,
  rootId: string | undefined,
  people: readonly { readonly principalId: string; readonly you?: boolean }[] | undefined,
): UsageViewSummary {
  const rows = byCost(summary.rows).flatMap((row): UsageViewRow[] => {
    const { subject, ...counts } = row
    if (subject.kind === "organization") return []
    const base = {
      key: `${subject.kind}:${subject.id}`,
      kind: subject.kind,
      id: subject.id,
      name: nameOf(subject),
      ...counts,
    }
    if (subject.kind === "team")
      return [
        {
          ...base,
          opens: true,
          ...(subject.id === rootId ? {} : { limitScope: subject }),
        },
      ]
    const you = people?.some((each) => each.principalId === subject.id && each.you)
    return [{ ...base, limitScope: subject, ...(you ? { you: true } : {}) }]
  })
  return {
    total: summary.total,
    rows,
    ...(summary.unattributedMicros === undefined
      ? {}
      : { unattributedMicros: summary.unattributedMicros }),
    complete: summary.complete,
  }
}
