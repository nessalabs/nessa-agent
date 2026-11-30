/**
 * The Issues layout's gateway port on a real `@nessa/client`: the issue
 * methods and the issue feed of the client the project's gateway holds now.
 * Each call asks for the connected client, so a reconnect is followed; a feed
 * opened on a connection ends `disconnected` with it, and the follower opens
 * it again.
 *
 * It is the one place a workspace project becomes the gateway's project id:
 * the default Conversations channel is `default` there, every other channel
 * its own id, on whichever gateway holds it.
 */
import {
  issueBounds,
  type GithubApi,
  type IssueApi,
  type SubscriptionApi,
} from "@nessa/client"
import { gatewayChannelId } from "../../../workspace/adapters/gateway/gateway-views"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import { IssuesNotOffered, type IssuesGateway } from "../../application/ports"

/** What the port needs of a connected client. */
export interface IssueClient {
  readonly issues: IssueApi
  readonly subscriptions: Pick<SubscriptionApi, "issues">
  /** Lists the repositories a project can mirror; a client without it lists none. */
  readonly github?: Pick<GithubApi, "repositories">
}

/** The gateway's id for a workspace project. */
export function gatewayProjectId(project: string): string {
  return gatewayChannelId(parseQualifiedId(project).rawId) ?? "default"
}

export function issueGateway(connected: () => Promise<IssueClient>): IssuesGateway {
  const issues = async () => (await connected()).issues
  return {
    bounds: issueBounds,
    follow: async (project, events, options) =>
      (await connected()).subscriptions.issues(
        gatewayProjectId(project),
        events,
        options,
      ),
    page: async (subscriptionId, options) =>
      (await issues()).page(subscriptionId, options),
    read: async (issueId, options) => (await issues()).read(issueId, options),
    readText: async (params) => (await issues()).readText(params),
    create: async ({ project, ...params }) =>
      (await issues()).create({ ...params, projectId: gatewayProjectId(project) }),
    setStatus: async (params) => (await issues()).setStatus(params),
    handOff: async (params) => (await issues()).handOff(params),
    comment: async (params) => (await issues()).comment(params),
    readSource: async (project) => (await issues()).readSource(gatewayProjectId(project)),
    setSource: async ({ project, ...params }) =>
      (await issues()).setSource({ ...params, projectId: gatewayProjectId(project) }),
    sync: async (project) => (await issues()).sync(gatewayProjectId(project)),
    repositories: async () => {
      const { github } = await connected()
      if (!github) throw new IssuesNotOffered()
      return github.repositories()
    },
  }
}

/**
 * The issue side of a gateway client the window already holds. A client
 * built without it (an older test double) has no issues to give, and every
 * call says so.
 */
export function asIssueClient(client: object): IssueClient {
  const candidate = client as Partial<IssueClient>
  if (candidate.issues === undefined || candidate.subscriptions?.issues === undefined)
    throw new IssuesNotOffered()
  return candidate as IssueClient
}
