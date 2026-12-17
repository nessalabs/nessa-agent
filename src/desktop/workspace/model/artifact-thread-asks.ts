import type { ArtifactComment } from "./artifacts"
import type { Message } from "./transcript"

/**
 * What a comment thread shows of the asks sent from it: the agent working
 * while any ask naming the thread has not ended, otherwise "no-reply" when
 * the newest ask ended without a reply the agent wrote for it, judged only
 * once the comments read after the latest change answered (`commentsSettled`),
 * so a reply still being read never shows as none. Worked out from
 * the chat as read, never stored (docs/state/services/desktop/workspace/
 * artifact-thread-working.md).
 */
export type ThreadAskShown = "working" | "no-reply"

export function threadAsksShown(
  messages: readonly Message[],
  artifactId: string,
  comments: readonly ArtifactComment[],
  commentsSettled: boolean,
): ReadonlyMap<string, ThreadAskShown> {
  const working = new Set<string>()
  const newestEnded = new Map<string, readonly string[]>()
  for (const message of messages) {
    if (message.role !== "user") continue
    const thread = message.artifact?.commentId
    const turn = message.threadAsk
    if (!thread || !turn || message.artifact?.artifactId !== artifactId) continue
    if (turn.working) working.add(thread)
    else newestEnded.set(thread, turn.executions)
  }
  const shown = new Map<string, ThreadAskShown>()
  for (const comment of comments) {
    if (working.has(comment.commentId)) {
      shown.set(comment.commentId, "working")
      continue
    }
    const executions = newestEnded.get(comment.commentId)
    if (!executions || !commentsSettled) continue
    const answered = comment.replies.some(
      (reply) =>
        reply.author.kind === "agent" &&
        reply.author.executionId !== undefined &&
        executions.includes(reply.author.executionId),
    )
    if (!answered) shown.set(comment.commentId, "no-reply")
  }
  return shown
}
