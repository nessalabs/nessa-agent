import { messageText, type TurnMessage } from "./transcript"

export function followUpWaiting(
  outbox: readonly TurnMessage[],
  askId: string,
): "waiting" | "sending" | "failed" | undefined {
  return outbox.filter((row) => row.followUpOf === askId).at(-1)?.delivery?.state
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
