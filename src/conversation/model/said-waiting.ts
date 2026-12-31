export interface Waiting {
  readonly text?: string
  readonly attachments?: readonly unknown[]
  readonly files?: readonly unknown[]
  readonly uploads?: readonly unknown[]
}

export function isSaid({ text, attachments, files, uploads }: Waiting): boolean {
  return !!text || [attachments, files, uploads].some((held) => !!held?.length)
}

export function saidInOrder<T extends Waiting & { readonly turnId: string }>(
  waiting: readonly T[],
  order: readonly string[],
): string[] {
  const next = order.values()
  return waiting.map((turn) =>
    isSaid(turn) ? (next.next().value ?? turn.turnId) : turn.turnId,
  )
}
