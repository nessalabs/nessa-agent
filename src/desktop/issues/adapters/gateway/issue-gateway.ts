import {
  issueBounds,
  type GithubApi,
  type IssueApi,
  type IssueSlotCall,
} from "@nessa/client"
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
  readonly issues: IssueApi
  readonly github?: Pick<GithubApi, "repositories">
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
  const issues = async () => (await connected()).issues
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
      yield* (await issues()).follow(what, options)
    },
    children: async (issue, cursor) =>
      (await issues()).children({
        issue,
        ...whose,
        ...(cursor === undefined ? {} : { cursor: { number: cursor } }),
      }),
    read: async (issueId, options) =>
      (await issues()).read(issueId, { ...options, ...whose }),
    readText: async (params) => (await issues()).readText({ ...params, ...whose }),
    create: async ({ project, ...params }) =>
      (await issues()).create({ ...params, projectId: gatewayProjectId(project) }),
    setStatus: async (params) => (await issues()).setStatus(params),
    handOff: async (params) => (await issues()).handOff(params),
    comment: async (params) => (await issues()).comment({ ...params, ...whose }),
    readSource: async (project) => (await issues()).readSource(gatewayProjectId(project)),
    setSource: async ({ project, ...params }) =>
      (await issues()).setSource({ ...params, projectId: gatewayProjectId(project) }),
    sync: async (project) => (await issues()).sync(gatewayProjectId(project)),
    readGithub: async (issueId, refresh) => (await issues()).readGithub(issueId, refresh),
    ...(owner
      ? {}
      : {
          slot: async (issueId: string) =>
            (await issues()).slot({ issue: issueId, slot: "issue.details" }),
          slotCall: async (params: { page: string; call: IssueSlotCall }) =>
            (await issues()).slotCall(params),
          slotClose: async (pageId: string) =>
            (await issues()).slotClose({ page: pageId }),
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
              const { status } = await api.sync(projectId, version)
              if (status.sourceVersion !== version) throw new IssuesNotOffered()
            } else {
              const current = await api.readSource(projectId)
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
    repositories: async () => {
      const { github } = await connected()
      if (!github) throw new IssuesNotOffered()
      return github.repositories()
    },
  }
}

export function asIssueClient(client: object): IssueClient {
  const candidate = client as Partial<IssueClient>
  if (candidate.issues === undefined) throw new IssuesNotOffered()
  return candidate as IssueClient
}
