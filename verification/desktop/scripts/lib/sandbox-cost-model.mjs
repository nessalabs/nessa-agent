import { random } from "./seeded-random.mjs"

const DAY = 86_400
const MONTH = 30 * DAY

/**
 * Turn arrivals for `chats` team chats over `days` working days. Each chat
 * is worked on for `activeHours` in a row each day, starting between 08:00
 * and 12:00; inside that window turns arrive as a Poisson process and last
 * an exponentially distributed time. Times are seconds from the first day.
 */
export function poissonTrace({
  chats,
  days,
  activeHours,
  turnsPerActiveHour,
  turnSeconds,
  seed,
}) {
  const next = random(seed)
  const exponential = (mean) => -Math.log(1 - next()) * mean
  return Array.from({ length: chats }, () => {
    const turns = []
    for (let day = 0; day < days; day += 1) {
      const start = day * DAY + (8 + next() * 4) * 3600
      const end = start + activeHours * 3600
      let at = start + exponential(3600 / turnsPerActiveHour)
      while (at < end) {
        turns.push({ at, seconds: Math.max(1, exponential(turnSeconds)) })
        at += exponential(3600 / turnsPerActiveHour)
      }
    }
    return turns
  })
}

/**
 * One chat's sandbox under an idle budget: it wakes for a turn that finds it
 * asleep, a turn that arrives while another runs waits for it, and it sleeps
 * `idleAfterSeconds` after its last turn ended. Each wake and each sleep
 * keeps it up for `wakeSeconds` and `sleepSeconds` more.
 */
export function replay(turns, { idleAfterSeconds, wakeSeconds = 0, sleepSeconds = 0 }) {
  let awakeSeconds = 0
  let wakes = 0
  let waited = 0
  let wokeAt = null
  let busyUntil = null
  const close = () => {
    awakeSeconds += busyUntil + idleAfterSeconds + sleepSeconds - wokeAt
  }
  for (const turn of [...turns].sort((a, b) => a.at - b.at)) {
    if (wokeAt === null || turn.at > busyUntil + idleAfterSeconds) {
      if (wokeAt !== null) close()
      wakes += 1
      waited += 1
      wokeAt = turn.at
      busyUntil = turn.at + wakeSeconds + turn.seconds
    } else {
      busyUntil = Math.max(busyUntil, turn.at) + turn.seconds
    }
  }
  if (wokeAt !== null) close()
  return { awakeSeconds, wakes, turns: turns.length, turnsThatWaited: waited }
}

/**
 * Dollars for the traced days: awake time at the provider's awake price, the
 * disk a sleeping sandbox keeps and its snapshot for the whole period, and a
 * price per wake.
 */
export function cost({ awakeSeconds, wakes, chats, days }, price) {
  const months = (days * DAY) / MONTH
  return (
    awakeSeconds * price.awakePerSecond +
    chats * months * price.asleepDiskGb * price.asleepDiskPerGbMonth +
    chats * months * price.snapshotGb * price.snapshotPerGbMonth +
    wakes * price.perWake +
    months * (price.flatPerMonth ?? 0)
  )
}

/** The replay of every chat of a trace, added up. */
export function replayAll(trace, options) {
  const total = { awakeSeconds: 0, wakes: 0, turns: 0, turnsThatWaited: 0 }
  for (const turns of trace) {
    const one = replay(turns, options)
    for (const key of Object.keys(total)) total[key] += one[key]
  }
  return total
}

/** The value at fraction `q` of `values`, nearest rank. */
export function quantile(values, q) {
  if (values.length === 0) return null
  const sorted = [...values].sort((a, b) => a - b)
  return sorted[
    Math.min(sorted.length - 1, Math.max(0, Math.ceil(q * sorted.length) - 1))
  ]
}
