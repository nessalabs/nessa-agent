export {
  type GithubFeedCalls,
  type GithubFeedGateway,
  type GithubFeedOutcome,
} from "./adapters/github-feed-gateway"
export { guideWriter } from "./adapters/store/guide-writer"
export { GithubFeedProvider, type ConnectedFeed } from "./ui/github-issues-context"
export { type GithubIssuesViewProps } from "./ui/github-issues-view"
export {
  fromGatewayFeed,
  type GithubFeedData,
  type GithubIssueItem,
  type GithubPullItem,
} from "./model/github-issues-model"

export const loadGithubIssuesView = () => import("./ui/github-issues-view")
