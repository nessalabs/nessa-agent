import type { ArtifactComment } from "./artifacts"
import type { Message } from "./transcript"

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
