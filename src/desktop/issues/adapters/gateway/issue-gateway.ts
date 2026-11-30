/**
 * The Issues layout's gateway port on a real `@nessa/client`: the issue
 * methods and the issue feed of the client the project's gateway holds now.
 * Each call asks for the connected client, so a reconnect is followed; a feed
 * opened on a connection ends `disconnected` with it, and the follower opens
 * it again.
 */
import type { GithubApi, IssueApi, SubscriptionApi } from "@nessa/client"
import { IssuesNotOffered, type IssuesGateway } from "../../application/ports"

/** What the port needs of a connected client. */
export interface IssueClient {
  readonly issues: IssueApi
  readonly subscriptions: Pick<SubscriptionApi, "issues">
  /** Lists the repositories a project can mirror; a client without it lists none. */
  readonly github?: Pick<GithubApi, "repositories">
}

/** The gateway keeps text with \n line endings and refuses a \r; text pasted from elsewhere may carry one. */
const unixLines = (text: string) => text.replace(/\r\n?/g, "\n")

export function issueGateway(connected: () => Promise<IssueClient>): IssuesGateway {
  const issues = async () => (await connected()).issues
  return {
    follow: async (projectId, events, options) =>
      (await connected()).subscriptions.issues(projectId, events, options),
    page: async (subscriptionId, options) =>
      (await issues()).page(subscriptionId, options),
    read: async (issueId, options) => (await issues()).read(issueId, options),
    readText: async (params) => (await issues()).readText(params),
    create: async (params) =>
      (await issues()).create(
        params.description === undefined
          ? params
          : { ...params, description: unixLines(params.description) },
      ),
    setStatus: async (params) => (await issues()).setStatus(params),
    handOff: async (params) => (await issues()).handOff(params),
    comment: async (params) =>
      (await issues()).comment({ ...params, body: unixLines(params.body) }),
    readSource: async (projectId) => (await issues()).readSource(projectId),
    setSource: async (params) => (await issues()).setSource(params),
    sync: async (projectId) => (await issues()).sync(projectId),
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
