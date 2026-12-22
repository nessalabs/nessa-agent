import type { WorkspaceFailureReason } from "./failure"
import { messageText, type Delivery, type TurnMessage } from "./transcript"

export type FollowUpProblem = "gone" | "unconfirmed" | "refused"

export function changeOfPlan(
  words: string,
  decided: { readonly question: string; readonly answer: string },
): string {
  return `Change of plan: ${words}\n\nAbout “${decided.question}”, answered “${decided.answer}”.`
}

export function followUpDelivery(
  outbox: readonly TurnMessage[],
  askId: string,
  lastId: string | undefined,
): Delivery | undefined {
  const row = outbox
    .filter((each) =>
      lastId === undefined ? each.followUpOf === askId : each.id === lastId,
    )
    .at(-1)
  return row?.delivery
}

export function followUpProblem(reason: WorkspaceFailureReason): FollowUpProblem {
  switch (reason) {
    case "not-waiting":
      return "gone"
    case "unavailable":
      return "unconfirmed"
    default:
      return "refused"
  }
}

export function retriedFollowUp({
  outbox,
  delivered,
  last,
  askId,
  text,
}: {
  outbox: readonly TurnMessage[]
  delivered: readonly { readonly id: string }[]
  last: { readonly id: string; readonly text: string } | undefined
  askId: string
  text: string
}): { readonly id: string; readonly delivered: boolean } | undefined {
  if (last?.text === text && delivered.some((message) => message.id === last.id))
    return { id: last.id, delivered: true }
  const failed = outbox
    .filter(
      (row) =>
        row.followUpOf === askId &&
        row.delivery?.state === "failed" &&
        messageText(row) === text,
    )
    .at(-1)
  return failed && { id: failed.id, delivered: false }
}
