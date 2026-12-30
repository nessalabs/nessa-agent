import type { GithubFeedCalls } from "../../github-issues/adapters/github-feed-gateway"
import type { ChangesSource } from "../../workspace/application/ports"
import type { ChatIds } from "../../workspace/model/chat-place"
import type { ChatFactsSource } from "./chat-facts-reads"

export function chatFactsSource({
  changes,
  connected,
  chats,
}: {
  readonly changes: Pick<ChangesSource, "glance">
  readonly connected: (gatewayId: string) => Promise<Pick<GithubFeedCalls, "issues">>
  readonly chats: Pick<ChatIds, "runsOn">
}): ChatFactsSource {
  const gatewayOf = (sessionId: string) => chats.runsOn(sessionId).gatewayId
  return {
    gatewayOf,
    async code(sessionId) {
      const seen = await changes.glance(sessionId)
      if (seen.state === "moved") throw new Error("The folder changed while it was read")
      if (seen.state !== "ready") return { kind: "none" }
      const { repository, totals, truncated } = seen
      return {
        kind: "repository",
        name: repository.name,
        branch: repository.branch,
        github: repository.github,
        ...totals,
        whole: !truncated,
      }
    },
    async pull(sessionId, github, branch) {
      const { findPull } =
        await import("../../github-issues/adapters/github-feed-gateway")
      return findPull(await connected(gatewayOf(sessionId)), github, branch)
    },
  }
}
