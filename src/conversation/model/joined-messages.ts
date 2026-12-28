export interface JoinedMessage {
  readonly steeringTarget?: string
  readonly steeringOffset?: number
}

interface PlacedPart {
  readonly offset: number
  readonly kind: string
  readonly messageId?: string
}

export interface AnswerRun<P, M> {
  readonly joined: readonly M[]
  readonly parts: readonly P[]
}

export function joinedByTurn<M extends JoinedMessage>(
  messages: readonly M[],
  answers: ReadonlySet<string>,
): ReadonlyMap<string, readonly M[]> {
  const byTurn = new Map<string, M[]>()
  for (const message of messages) {
    if (!message.steeringTarget || !answers.has(message.steeringTarget)) continue
    if (message.steeringOffset === undefined)
      throw new Error("Injected input has no observation offset")
    const list = byTurn.get(message.steeringTarget)
    if (list) list.push(message)
    else byTurn.set(message.steeringTarget, [message])
  }
  for (const list of byTurn.values())
    list.sort((a, b) => (a.steeringOffset ?? 0) - (b.steeringOffset ?? 0))
  return byTurn
}

const goesOn = (last: PlacedPart | undefined, part: PlacedPart): boolean =>
  part.messageId !== undefined &&
  last?.kind === part.kind &&
  last.messageId === part.messageId

export function answerRuns<P extends PlacedPart, M extends JoinedMessage>(
  parts: readonly P[],
  joined: readonly M[] = [],
): readonly AnswerRun<P, M>[] {
  let run: { joined: readonly M[]; parts: P[] } = { joined: [], parts: [] }
  const runs = [run]
  let next = 0
  const place = (through: number) => {
    const later = joined.findIndex(
      (message, at) => at >= next && (message.steeringOffset ?? 0) > through,
    )
    const to = later < 0 ? joined.length : later
    if (to === next) return
    run = { joined: joined.slice(next, to), parts: [] }
    next = to
    runs.push(run)
  }
  for (const part of parts) {
    if (next < joined.length && !goesOn(run.parts.at(-1), part)) place(part.offset)
    run.parts.push(part)
  }
  place(Infinity)
  return runs
}
