import type { Conversation } from "../../model"

export function waitsForAnswer({ remote }: Conversation): boolean {
  return (
    remote !== undefined &&
    remote.permissions.length +
      remote.reviewsWaiting.length +
      remote.questions.length +
      remote.questionsWaiting.length >
      0
  )
}
