import { isDeepStrictEqual } from "node:util"
import { nothingToDo, offerPlan } from "../../../src/desktop/org-link/model/offer-plan.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/OrgOfferKeeper.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/OrgOfferKeeper.cfg"
const GATEWAY_KEY = "mac-1"

function toSubjects(subjects) {
  return [...subjects].sort().map((id) => ({ kind: "person", id }))
}

function toSentOffers(offers) {
  return offers.map((offer) => ({
    offerId: String(offer.id),
    gatewayKey: GATEWAY_KEY,
    subject: { kind: "person", id: offer.s },
    offeredAtMs: offer.id,
  }))
}

function expectedPosts(wanted, offers) {
  return [...wanted]
    .filter((subject) => !offers.some((offer) => offer.s === subject))
    .sort()
}

function expectedWithdrawals(wanted, offers) {
  const wantedSet = new Set(wanted)
  return offers
    .filter((offer) => {
      if (!wantedSet.has(offer.s)) return true
      return offers.some((other) => other.s === offer.s && other.id < offer.id)
    })
    .map((offer) => offer.id)
    .sort((a, b) => a - b)
}

function actionName(prev, next) {
  if (isDeepStrictEqual(prev, next)) return "noop"
  if (next.changes > prev.changes) return "Change"
  for (const w of Object.keys(next.pc).sort()) {
    if (prev.pc[w] === "idle" && !prev.asked[w] && next.asked[w]) return `Tick:${w}`
    if (prev.pc[w] === "idle" && prev.asked[w] && !next.asked[w]) return `Start:${w}`
    if (prev.pc[w] === "renew" && next.pc[w] === "readO") return `RenewWrite:${w}`
    if (prev.pc[w] === "readO" && next.pc[w] !== "readO") return `ReadO:${w}`
    if (prev.pc[w] === "act" && next.nextId > prev.nextId) return `Post:${w}`
    if (prev.pc[w] === "act" && next.offers.length < prev.offers.length) {
      return `Withdraw:${w}`
    }
    if (prev.pc[w] === "act" && next.pc[w] === "idle") return `ActDone:${w}`
    if (prev.pc[w] === "act") return `Act:${w}`
  }
  throw new Error(`Unmapped OrgOfferKeeper transition: ${JSON.stringify({ prev, next })}`)
}

function observeWith(planFn) {
  return (state) => {
    const windows = {}
    for (const w of Object.keys(state.pc).sort()) {
      const plan = planFn(
        toSubjects(state.seenWanted[w]),
        toSentOffers(state.seenOffers[w]),
        GATEWAY_KEY,
      )
      windows[w] = {
        post: plan.post.map((subject) => subject.id).sort(),
        withdraw: plan.withdraw
          .map((id) => Number.parseInt(id, 10))
          .sort((a, b) => a - b),
        after: nothingToDo(plan) ? "idle" : "act",
      }
    }
    return windows
  }
}

function brokenKeepsDuplicates(wanted, sent, gatewayKey) {
  const wants = new Set(wanted.map((subject) => `${subject.kind}:${subject.id}`))
  const kept = new Set()
  const withdraw = []
  for (const offer of sent) {
    if (offer.gatewayKey !== gatewayKey) continue
    const subjectKey = `${offer.subject.kind}:${offer.subject.id}`
    if (!wants.has(subjectKey)) withdraw.push(offer.offerId)
    else kept.add(subjectKey)
  }
  const post = wanted.filter((subject) => !kept.has(`${subject.kind}:${subject.id}`))
  return { post, withdraw }
}

export const orgOfferKeeperReplay = {
  id: "desktop-workspace-org-offer-keeper",
  name: "OrgOfferKeeper",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/org-link/model/offer-plan.ts"],
  defaultSeed: 42,
  init: (tla) => tla,
  step: (prev, next) => ({
    action: actionName(prev, next),
    state: next,
  }),
  observe: observeWith(offerPlan),
  expect: (tla) => {
    const windows = {}
    for (const w of Object.keys(tla.pc).sort()) {
      const post = expectedPosts(tla.seenWanted[w], tla.seenOffers[w])
      const withdraw = expectedWithdrawals(tla.seenWanted[w], tla.seenOffers[w])
      windows[w] = {
        post,
        withdraw,
        after: post.length === 0 && withdraw.length === 0 ? "idle" : "act",
      }
    }
    return windows
  },
  negativeControls: [
    {
      name: "keeps-duplicate-offers",
      description:
        "Skips withdrawing duplicate offers for a wanted subject (breaks Settled and WithdrawalsFor).",
      observe: observeWith(brokenKeepsDuplicates),
    },
  ],
}
