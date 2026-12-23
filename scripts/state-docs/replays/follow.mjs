import {
  connected,
  ended,
  lost,
  newFollow,
  opened,
  received,
  rested,
  take,
  thrown,
} from "../../../packages/nessa-client/src/domain/model/follow.ts"

const ROOM = 1

const placeOf = ({ scope, at }) => (at === 0 ? undefined : `${scope}/${at}`)

const operations = {
  receive: (follow, part) => received(follow, follow.open, part).follow,
}

function receive(follow, frame, ops) {
  if (frame.kind === "refused") {
    return ended(follow, follow.open, { again: false, refusal: "refused" })
  }
  if (frame.kind === "again") return rested(ended(follow, follow.open, { again: true }))
  return ops.receive(follow, {
    change: placeOf(frame.to),
    place: placeOf(frame.to),
    ...(frame.whole ? { whole: true } : {}),
  })
}

function stepWith(ops) {
  return (prev, next, follow) => {
    if (prev.linked && !next.linked) return { action: "Lose", state: lost(follow) }
    if (!prev.linked && next.linked)
      return { action: "Connect", state: connected(follow) }
    if (prev.phase === "between" && next.phase === "following") {
      return { action: "Open", state: opened(follow) ?? follow }
    }
    if (prev.phase === "refused" && next.phase === "thrown") {
      return { action: "Throw", state: thrown(follow)?.follow ?? follow }
    }
    if (prev.down.length === 1 && next.down.length === 0) {
      return { action: "Receive", state: receive(follow, prev.down[0], ops) }
    }
    if (next.waiting.length < prev.waiting.length) {
      return { action: "Take", state: take(follow)?.follow ?? follow }
    }
    return { action: "Gateway", state: follow }
  }
}

const dropsWithoutStopping = {
  ...operations,
  receive: (follow, part) => {
    const next = received(follow, follow.open, part)
    return next.stop ? follow : next.follow
  },
}

const startsOnTop = {
  ...operations,
  receive: (follow, part) =>
    received(follow, follow.open, { change: part.change, place: part.place }).follow,
}

export const followReplay = {
  id: "gateway-follow",
  name: "FollowChanges",
  spec: "docs/state/tla/services/gateway/FollowChanges.tla",
  config: "docs/state/tla/services/gateway/FollowChanges.cfg",
  sources: ["packages/nessa-client/src/domain/model/follow.ts"],
  defaultSeed: 3,
  init: () => newFollow({ connected: true, room: ROOM }),
  step: stepWith(operations),
  observe: (follow) => ({
    phase: follow.phase.at === "over" ? "thrown" : follow.phase.at,
    connected: follow.connected,
    held: follow.place ?? null,
    waiting: follow.waiting
      ? { start: follow.waiting.start, upTo: follow.waiting.place ?? null }
      : null,
  }),
  expect: (tla) => {
    const last = tla.waiting[tla.waiting.length - 1]
    return {
      phase: tla.phase,
      connected: tla.linked,
      held: placeOf(tla.held) ?? null,
      waiting: last ? { start: last.whole, upTo: placeOf(last.to) } : null,
    }
  },
  negativeControls: [
    {
      name: "drops-without-stopping",
      description: "Drops a change that has no room and goes on as if it had it.",
      step: stepWith(dropsWithoutStopping),
    },
    {
      name: "starts-on-top",
      description: "Puts a fresh start on top of what waits.",
      step: stepWith(startsOnTop),
    },
  ],
}
