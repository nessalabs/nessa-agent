import { useCallback, useMemo } from "react"
import { shallowEqual } from "react-redux"
import type { IssueCard } from "@nessa/client/internal"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectChannels } from "../../workspace/adapters/store/selectors"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { everyProject } from "../model/feed-key"
import type { GatewayCopy, ProjectOf } from "../model/every-project"
import {
  selectProjectCopy,
  type IssueDetailData,
  type IssuesState,
} from "../adapters/store/issues-store"
import { useFollowProject, useIssues } from "./issues-context"

export type EveryCopy = GatewayCopy<IssueCard, IssueDetailData>

export function useIssueGateways(): readonly string[] {
  return useWorkspaceSelector(
    (state) => [
      ...new Set(
        selectChannels(state).map((channel) => parseQualifiedId(channel.id).gatewayId),
      ),
    ],
    shallowEqual,
  )
}

export function useEveryCopies(): readonly EveryCopy[] {
  const gateways = useIssueGateways()
  const copies = useWorkspaceSelector(
    (state) =>
      gateways.map((gatewayId) =>
        selectProjectCopy(
          state as unknown as { issues: IssuesState },
          everyProject(gatewayId),
        ),
      ),
    shallowEqual,
  )
  return useMemo(
    () =>
      gateways.map((gatewayId, index) => ({
        gatewayId,
        copy: copies[index] as EveryCopy["copy"],
      })),
    [gateways, copies],
  )
}

export function useProjectOf(): ProjectOf {
  const issues = useIssues()
  return useCallback(
    (gatewayId, projectId) =>
      issues.gatewayById(gatewayId)?.projectOf(projectId) ?? projectId,
    [issues],
  )
}

function FollowEvery({ gatewayId }: { gatewayId: string }) {
  useFollowProject(everyProject(gatewayId))
  return null
}

export function EveryProjectFeeds() {
  const gateways = useIssueGateways()
  return (
    <>
      {gateways.map((gatewayId) => (
        <FollowEvery key={gatewayId} gatewayId={gatewayId} />
      ))}
    </>
  )
}
