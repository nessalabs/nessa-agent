const works = (note) => ({ result: "works", note })
const broken = (note) => ({ result: "broken", note })
const unknown = (note) => ({ result: "unknown", note })

const seconds = (ms) => `${(ms / 1000).toFixed(1)} s`
const count = (many, one) => `${many} ${one}${many === 1 ? "" : "s"}`

function atMost(value, limit, tell, missing) {
  if (!Number.isFinite(value)) return unknown(missing)
  return value <= limit ? works(tell(value)) : broken(`${tell(value)}, at most ${limit} wanted`)
}

function within(value, limitMs, what, missing) {
  if (!Number.isFinite(value)) return unknown(missing)
  const note = `${what} after ${seconds(value)}`
  return value <= limitMs ? works(note) : broken(`${note}, ${seconds(limitMs)} wanted`)
}

function worstOf(results) {
  const found =
    results.find(({ result }) => result === "broken") ??
    results.find(({ result }) => result === "unknown")
  return { result: found?.result ?? "works", note: results.map(({ note }) => note).join("; ") }
}

const PROMPTS = "the questions of macOS were not counted"

export const CHECKS = {
  "prompts-update": ({ first, again, next, vaultKey }) =>
    vaultKey === true
      ? worstOf([
          atMost(first?.prompts, 0, (n) => `${count(n, "question")} at the first start`, PROMPTS),
          atMost(again?.prompts, 0, (n) => `${count(n, "question")} when started again`, PROMPTS),
          atMost(next?.prompts, 1, (n) => `${count(n, "question")} after the next build`, PROMPTS),
        ])
      : unknown("the vault was not made, so the next build had no key to ask for"),
  startup: ({ first, again, next }) =>
    worstOf([
      within(first?.windowMs, 8000, "first window", "no window was seen at the first start"),
      within(again?.windowMs, 2000, "window", "no window was seen when started again"),
      within(next?.readyMs, 10_000, "ready after an update", "Nessa never said it was ready"),
    ]),
  reconnect: ({ reconnect }) => {
    if (reconnect === undefined) return unknown("the connection was not cut")
    if (reconnect.lost === undefined)
      return works("the window never had to say that the connection was gone")
    if (reconnect.back === undefined)
      return broken("the window still said that the connection was gone after 30 s")
    return within(reconnect.back, 5000, "connected again", "")
  },
  quits: ({ running }) =>
    running === undefined
      ? unknown("what runs was not counted")
      : running.windows === 1 && running.panels === 1 && running.gateways === 1
        ? works("one Nessa, one panel and one server run after an update")
        : broken(
            `${running.windows} Nessa, ${running.panels} panels and ${running.gateways} servers run after an update`,
          ),
}

export function judge(facts) {
  return Object.fromEntries(
    Object.entries(CHECKS).map(([check, decide]) => [check, decide(facts)]),
  )
}
