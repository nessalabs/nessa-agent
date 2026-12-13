export {
  githubFeedGateway,
  type GithubFeedClient,
  type GithubFeedGateway,
  type GithubFeedOutcome,
} from "./adapters/github-feed-gateway"
export { GithubFeedProvider } from "./ui/github-issues-context"
export { type GithubIssuesViewProps } from "./ui/github-issues-view"
export {
  fromGatewayFeed,
  type GithubFeedData,
  type GithubIssueItem,
  type GithubPullItem,
} from "./model/github-issues-model"

export const loadGithubIssuesView = () => import("./ui/github-issues-view")
