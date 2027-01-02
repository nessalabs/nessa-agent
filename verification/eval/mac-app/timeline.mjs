const MACOS_ASKS = new Set([
  "SecurityAgent",
  "UserNotificationCenter",
  "universalAccessAuthWarn",
  "CoreServicesUIAgent",
])

export function readTimeline(text) {
  return text
    .split("\n")
    .filter((line) => line.endsWith("}"))
    .map((line) => JSON.parse(line))
}

export function firstShown(events, { owner, from, large = 0 }) {
  return events.find(
    (event) =>
      event.event === "shown" &&
      event.owner === owner &&
      event.at >= from &&
      event.width >= large,
  )
}

export function prompts(events, from, until = Infinity) {
  const seen = new Map()
  for (const event of events)
    if (
      event.event === "shown" &&
      MACOS_ASKS.has(event.owner) &&
      event.at >= from &&
      event.at <= until &&
      event.width >= 100
    )
      seen.set(event.id, event)
  return [...seen.values()]
}

export function following(events, leader, follower, from, until) {
  const at = new Map()
  const places = { leader: undefined, follower: undefined }
  const gaps = []
  let leaderMoved = false
  let rest
  for (const event of events) {
    if (event.at > until) break
    const which =
      event.id === leader ? "leader" : event.id === follower ? "follower" : undefined
    if (which === undefined) continue
    if (event.event === "gone") return undefined
    const before = places[which]
    if (which === "leader" && event.at >= from && before !== undefined)
      leaderMoved ||= before.x !== event.x || before.y !== event.y
    places[which] = { x: event.x, y: event.y }
    if (places.leader === undefined || places.follower === undefined) continue
    const offset = {
      x: places.follower.x - places.leader.x,
      y: places.follower.y - places.leader.y,
    }
    if (event.at < from) {
      rest = offset
      continue
    }
    rest ??= offset
    at.set(event.at, Math.hypot(offset.x - rest.x, offset.y - rest.y))
  }
  gaps.push(...at.values())
  if (!leaderMoved || gaps.length === 0) return undefined
  const sorted = gaps.toSorted((a, b) => a - b)
  return {
    typical: Math.round(sorted[Math.floor(sorted.length / 2)]),
    worst: Math.round(sorted.at(-1)),
    end: Math.round(gaps.at(-1)),
  }
}

export function lastPlace(events, id) {
  const last = events.findLast((event) => event.id === id)
  return last === undefined || last.event === "gone" ? undefined : last
}

export function touches(one, other) {
  return (
    one.x <= other.x + other.width &&
    other.x <= one.x + one.width &&
    one.y <= other.y + other.height &&
    other.y <= one.y + one.height
  )
}

export function startMarks(log) {
  const marks = []
  for (const line of log.split("\n")) {
    const mark = /mark="?(\w+)"?/.exec(line)?.[1]
    const ms = /since_process_start_ms=(\d+)/.exec(line)?.[1]
    if (mark !== undefined && ms !== undefined) marks.push({ mark, ms: Number(ms) })
  }
  return marks
}
