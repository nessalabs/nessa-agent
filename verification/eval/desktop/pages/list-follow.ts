export function tellList(
  tell: (event: string, payload: unknown) => void,
  followId: unknown,
  conversations: readonly Record<string, unknown>[],
  serverNowMs: number,
): void {
  const parts = conversations.map(partsOf)
  const live = {
    part: 0,
    of: 1,
    serverNowMs,
    conversations: parts
      .map(({ live }) => live)
      .filter((one) => one.running || one.plan || one.questions),
  }
  tell("follows.changed", { followId, whole: true, more: true, change: { live } })
  tell("follows.changed", { followId, change: { rows: parts.map(({ row }) => row) } })
}

function partsOf({
  running,
  runningSinceMs,
  plan,
  questions,
  ...row
}: Record<string, unknown>) {
  const live = {
    conversationId: row.conversationId,
    running,
    ...(runningSinceMs === undefined ? {} : { runningSinceMs }),
    ...(plan === undefined ? {} : { plan }),
    ...(questions === undefined ? {} : { questions }),
  }
  return { row, live }
}
