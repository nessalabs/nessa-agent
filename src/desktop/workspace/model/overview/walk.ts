export type Step = "next" | "previous" | "first" | "last"

export function stepFrom(
  order: readonly string[],
  current: string | null,
  step: Step,
): string | null {
  if (order.length === 0) return null
  const at = current === null ? -1 : order.indexOf(current)
  if (step === "first") return order[0]
  if (step === "last") return order[order.length - 1]
  if (at < 0) return order[0]
  const to = step === "next" ? at + 1 : at - 1
  return order[Math.max(0, Math.min(order.length - 1, to))]
}

export function afterAnswer(
  requests: readonly string[],
  answered: string,
  settling: ReadonlySet<string>,
): string | null {
  const open = (id: string) => id !== answered && !settling.has(id)
  const at = requests.indexOf(answered)
  if (at < 0) return requests.find(open) ?? null
  return (
    requests.slice(at + 1).find(open) ??
    requests.slice(0, at).reverse().find(open) ??
    null
  )
}

export const answerPause = 250

export function takesAnswerKey(
  press: { readonly repeat: boolean; readonly at: number },
  movedAt: number | null,
): boolean {
  return !press.repeat && (movedAt === null || press.at - movedAt >= answerPause)
}
