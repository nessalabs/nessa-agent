import {
  issueBounds,
  openIssueSlot,
  type ClientGroups,
  type IssueApi,
  type IssueSlotCall,
} from "@nessa/client/internal"
import {
  channelIdFrom,
  gatewayChannelRef,
} from "../../../workspace/adapters/gateway/gateway-views"
import { parseQualifiedId, qualifyEntityId } from "../../../workspace/model/gateway-id"
import {
  IssuesNotOffered,
  type IssuesGateway,
  type ProviderOpen,
} from "../../application/ports"
import { sharedBoardOf, type BoardOwner } from "../../model/board-key"
import { isEveryProject } from "../../model/feed-key"

export interface IssueClient {
  readonly issues: Pick<IssueApi, "follow">
  readonly calls: Pick<ClientGroups, "issues" | "plugins">
}

export function gatewayProjectId(project: string): string {
  const shared = sharedBoardOf(project)?.project
  return gatewayChannelRef(shared ?? parseQualifiedId(project).rawId)
}

export function issueGateway(
  connected: () => Promise<IssueClient>,
  gatewayId: string,
  owner?: BoardOwner,
): IssuesGateway {
  const issues = async () => (await connected()).calls.issues
  const whose = owner === undefined ? {} : { owner }
  return {
    bounds: issueBounds,
    projectOf: (projectId) => qualifyEntityId(gatewayId, channelIdFrom(projectId)),
    follow: async function* (project, { closedSince, ...options }) {
      const what = {
        closedSince,
        ...whose,
        ...(isEveryProject(project) ? {} : { projectId: gatewayProjectId(project) }),
      }
      yield* (await connected()).issues.follow(what, options)
    },
    children: async (issue, cursor) =>
      (await issues()).listChildren({
        issue,
        ...whose,
        ...(cursor === undefined ? {} : { cursor: { number: cursor } }),
      }),
    read: async (issueId, options) =>
      (await issues()).get({ issue: issueId, ...options, ...whose }),
    readText: async (params) => (await issues()).getText({ ...params, ...whose }),
    create: async ({ project, ...params }) =>
      (await (await issues()).create({ ...params, projectId: gatewayProjectId(project) }))
        .issue,
    setStatus: async (params) => (await (await issues()).setStatus(params)).issue,
    handOff: async (params) => (await (await issues()).setLead(params)).issue,
    comment: async (params) => (await issues()).addComment({ ...params, ...whose }),
    setSource: async ({ project, ...params }) =>
      (await issues()).setSource({ ...params, projectId: gatewayProjectId(project) }),
    sync: async (project) =>
      (await issues()).syncSource({ projectId: gatewayProjectId(project) }),
    readGithub: async (issueId, refresh) =>
      (await issues()).getGithub({ issue: issueId, refresh }),
    ...(owner
      ? {}
      : {
          slot: async (issueId: string) => {
            const { issues, plugins } = (await connected()).calls
            return openIssueSlot(
              {
                openSlot: issues.openSlot,
                closeSlot: issues.closeSlot,
                readTransfer: plugins.readTransfer,
              },
              { issue: issueId, slot: "issue.details" },
            )
          },
          slotCall: async (params: { page: string; call: IssueSlotCall }) =>
            (await issues()).callSlot(params),
          slotClose: async (pageId: string) => {
            await (await issues()).closeSlot({ page: pageId })
          },
          providerBoard: async (
            project: string,
            version: number,
            poll: boolean,
            open?: ProviderOpen,
          ) => {
            if (sharedBoardOf(project) || isEveryProject(project))
              throw new IssuesNotOffered()
            const api = await issues()
            const projectId = gatewayProjectId(project)
            if (poll) {
              const { status } = await api.syncSource({
                projectId,
                providerSourceVersion: version,
              })
              if (status.sourceVersion !== version) throw new IssuesNotOffered()
            } else {
              const current = await api.getSource({ projectId })
              if (
                current.projectId !== projectId ||
                current.source.kind !== "provider" ||
                current.sync.sourceVersion !== version ||
                !current.availableProvider
              )
                throw new IssuesNotOffered()
              if (!current.sync.lastOutcome) return undefined
            }
            const { providerBoard } = await api.list({
              projectId,
              providerSourceVersion: version,
              ...(open && "reviews" in open ? { providerReviewsFor: open.reviews } : {}),
              ...(open && "discussion" in open
                ? { providerDiscussionFor: open.discussion }
                : {}),
            })
            if (providerBoard?.sourceVersion !== version) throw new IssuesNotOffered()
            return providerBoard
          },
        }),
    repositories: async () => (await connected()).calls.issues.listGithubRepositories(),
  }
}
