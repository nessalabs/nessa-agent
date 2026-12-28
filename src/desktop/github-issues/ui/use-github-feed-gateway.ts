import { useContext } from "react"
import {
  githubFeedGateway,
  type GithubFeedGateway,
} from "../adapters/github-feed-gateway"
import { GithubFeedContext, type ConnectedFeed } from "./github-issues-context"

const made = new WeakMap<ConnectedFeed, GithubFeedGateway>()

export function useGithubFeedGateway(): GithubFeedGateway | undefined {
  const { gateway } = useContext(GithubFeedContext)
  if (typeof gateway !== "function") return gateway
  const known = made.get(gateway) ?? githubFeedGateway({ connected: gateway })
  made.set(gateway, known)
  return known
}
