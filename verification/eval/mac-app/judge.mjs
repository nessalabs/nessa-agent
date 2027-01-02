const works = (note) => ({ result: "works", note })
const broken = (note) => ({ result: "broken", note })
const unknown = (note) => ({ result: "unknown", note })

const seconds = (ms) => `${(ms / 1000).toFixed(1)} s`
const count = (many, one) => `${many} ${one}${many === 1 ? "" : "s"}`

function atMost(value, limit, tell, missing) {
  if (!Number.isFinite(value)) return unknown(missing)
  return value <= limit
    ? works(tell(value))
    : broken(`${tell(value)}, at most ${limit} wanted`)
}

function within(value, limitMs, what, missing) {
  if (!Number.isFinite(value)) return unknown(missing)
  const note = `${what} after ${seconds(value)}`
  return value <= limitMs ? works(note) : broken(`${note}, ${seconds(limitMs)} wanted`)
}

function cameWith(afterMs) {
  if (!Number.isFinite(afterMs)) return unknown("the card was not timed")
  if (afterMs < -300)
    return broken(
      `the card came ${seconds(-afterMs)} before System Settings, with nothing to sit beside`,
    )
  return within(Math.max(0, afterMs), 1000, "the card came beside System Settings", "")
}

function besideSettings(beside) {
  if (beside === undefined) return unknown("its place was not seen")
  return beside
    ? works("it sits at that window")
    : broken("it sits away from that window")
}

function worstOf(results) {
  const found =
    results.find(({ result }) => result === "broken") ??
    results.find(({ result }) => result === "unknown")
  return {
    result: found?.result ?? "works",
    note: results.map(({ note }) => note).join("; "),
  }
}

function nessaInFront(starts) {
  if (starts.some((start) => start?.panelInFront === true))
    return broken("the panel took the place in front, so typing did not reach Nessa")
  return starts.every((start) => start?.panelInFront === false)
    ? works("the panel left Nessa in front")
    : unknown("the app in front was not seen")
}

const PROMPTS = "the questions of macOS were not counted"

export const CHECKS = {
  "prompts-update": ({ first, again, next, vaultKey }) =>
    vaultKey === true
      ? worstOf([
          atMost(
            first?.prompts,
            0,
            (n) => `${count(n, "question")} at the first start`,
            PROMPTS,
          ),
          atMost(
            again?.prompts,
            0,
            (n) => `${count(n, "question")} when started again`,
            PROMPTS,
          ),
          atMost(
            next?.prompts,
            1,
            (n) => `${count(n, "question")} after the next build`,
            PROMPTS,
          ),
        ])
      : unknown("the vault was not made, so the next build had no key to ask for"),
  startup: ({ first, second, again, next }) =>
    worstOf([
      within(
        first?.windowMs,
        30_000,
        "first window",
        "no window was seen at the first start",
      ),
      within(again?.windowMs, 5000, "window", "no window was seen when started again"),
      within(
        next?.readyMs,
        20_000,
        "ready after an update",
        "Nessa never said it was ready",
      ),
      nessaInFront([second, next]),
    ]),
  reconnect: ({ reconnect }) => {
    if (reconnect?.lost !== undefined && reconnect.back === undefined)
      return broken("a window still said that the connection was gone after 30 s")
    if (reconnect?.ended !== true)
      return unknown("the server was not ended, so nothing was cut")
    if (reconnect.server === undefined)
      return broken("no new server ran after the old one ended")
    if (reconnect.lost === undefined)
      return works(
        `a new server ran after ${seconds(reconnect.server)} and no window said the connection was gone`,
      )
    return within(reconnect.back, 5000, "connected again", "")
  },
  "one-icon": ({ running, dock }) => {
    if (running === undefined || dock === undefined)
      return unknown("what runs was not counted")
    const { windows, panels, gateways } = running
    const note = `after an update: ${count(windows, "app")}, ${count(panels, "panel")}, ${count(gateways, "server")}, in the Dock: ${dock.join(" and ") || "nothing"}`
    return windows === 1 && panels === 1 && gateways === 1 && dock.length === 1
      ? works(note)
      : broken(note)
  },
  "panel-crash": ({ panelCrash }) => {
    if (panelCrash === undefined) return unknown("the panel was not made to crash")
    if (panelCrash.back === undefined)
      return broken("the panel did not come back within 15 s after a crash")
    return worstOf([
      works(`the panel was back ${seconds(panelCrash.back)} after a crash`),
      panelCrash.said?.some((line) => line.includes("Nessa Panel crashed: signal"))
        ? works("the log says how it ended")
        : broken("the log does not say that it crashed"),
      panelCrash.stayedAway === undefined
        ? unknown("it was not ended on purpose afterwards")
        : panelCrash.stayedAway
          ? works("it stayed away when it was ended on purpose")
          : broken("it came back although it was ended on purpose"),
    ])
  },
  quits: ({ quit }) => {
    if (quit === undefined) return unknown("Nessa was not quit")
    const left = `still running: ${quit.left.join(" and ") || "nothing"}`
    return quit.ms === undefined
      ? broken(`Nessa did not quit within 15 s, ${left}`)
      : works(`gone after ${seconds(quit.ms)}, ${left}`)
  },
  "access-name": ({ card }) => {
    const words = card?.words ?? []
    if (words.length === 0) return unknown("no card was read")
    const note = `the card says "${words.join(" ")}"`
    return words.every((text) => /^drag nessa into/i.test(text))
      ? works(note)
      : broken(note)
  },
  "access-drag": ({ card }) => {
    if (card === undefined) return unknown("Allow was not pressed")
    return worstOf([
      atMost(card.pressed, 1, (n) => `Allow was pressed ${count(n, "time")}`, ""),
      cameWith(card.afterSettingsMs),
      besideSettings(card.beside),
      atMost(
        card.follows?.typical,
        25,
        (off) => `it is ${off} points behind a moving window`,
        "the card was not seen following",
      ),
      atMost(
        card.follows?.end,
        3,
        (off) => `it ends ${off} points off its place`,
        "the card was not seen following",
      ),
    ])
  },
}

export function judge(facts) {
  return Object.fromEntries(
    Object.entries(CHECKS).map(([check, decide]) => [check, decide(facts)]),
  )
}
