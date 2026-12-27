export interface OfferSubject {
  readonly kind: "person" | "group"
  readonly id: string
}

export interface SentOffer {
  readonly offerId: string
  readonly gatewayKey: string
  readonly subject: OfferSubject
  readonly offeredAtMs: number
}

export interface OfferPlan {
  readonly post: readonly OfferSubject[]
  readonly withdraw: readonly string[]
}

const key = (subject: OfferSubject) => `${subject.kind}:${subject.id}`

function older(a: SentOffer, b: SentOffer): number {
  if (a.offeredAtMs !== b.offeredAtMs) return a.offeredAtMs - b.offeredAtMs
  return a.offerId < b.offerId ? -1 : a.offerId > b.offerId ? 1 : 0
}

export function offerPlan(
  wanted: readonly OfferSubject[],
  sent: readonly SentOffer[],
  gatewayKey: string,
  complete = true,
): OfferPlan {
  const wants = new Set(wanted.map(key))
  const kept = new Map<string, SentOffer>()
  const withdraw: string[] = []
  for (const offer of [...sent]
    .filter((each) => each.gatewayKey === gatewayKey)
    .sort(older)) {
    const subject = key(offer.subject)
    if (kept.has(subject) || (complete && !wants.has(subject)))
      withdraw.push(offer.offerId)
    else kept.set(subject, offer)
  }
  const post: OfferSubject[] = []
  const posting = new Set<string>()
  for (const subject of wanted) {
    const each = key(subject)
    if (kept.has(each) || posting.has(each)) continue
    posting.add(each)
    post.push({ kind: subject.kind, id: subject.id })
  }
  return { post, withdraw }
}

export function nothingToDo(plan: OfferPlan): boolean {
  return plan.post.length === 0 && plan.withdraw.length === 0
}
