export interface PendingComment {
  readonly requestId: string
  readonly text: string
  readonly replyTo?: string
  readonly quote?: string
  readonly settlesAt?: number
}

export function pendingSent(
  pending: readonly PendingComment[],
  sent: PendingComment,
): readonly PendingComment[] {
  return [...pending.filter((row) => row.requestId !== sent.requestId), sent]
}

export function pendingAcknowledged(
  pending: readonly PendingComment[],
  requestId: string,
  change: number,
): readonly PendingComment[] {
  return pending.map((row) =>
    row.requestId === requestId ? { ...row, settlesAt: change } : row,
  )
}

export function pendingRefused(
  pending: readonly PendingComment[],
  requestId: string,
): readonly PendingComment[] {
  return pending.filter((row) => row.requestId !== requestId)
}

export function pendingStillShown(
  pending: readonly PendingComment[],
  listedChange: number,
): readonly PendingComment[] {
  return pending.filter(
    (row) => row.settlesAt === undefined || row.settlesAt > listedChange,
  )
}
