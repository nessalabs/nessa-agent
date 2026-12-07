/**
 * The conversation stress check's numbers and the seeded plan they make
 * (`conversation-stress.mjs`). Pure: the same numbers and seed give the same
 * plan on every machine, so a failure found at any size is replayed by
 * passing that run's numbers again.
 *
 * Each step's own number, its default and where it goes in the plan are the
 * `plan` export of its file under `../stress-steps/`; this file keeps the
 * numbers of the run as a whole and the rules that join steps together.
 *
 * Each number is a flag (`--rounds 40`) or, when no flag names it, an
 * environment variable (`NESSA_STRESS_ROUNDS=40`), else its default. The
 * defaults are the pull request's run: every kind of step at least once, in
 * about two minutes. The load run raises them.
 */
import { random } from "./seeded-random.mjs"
import { stepPlans } from "./stress-steps.mjs"

/** The numbers of the run as a whole, which no one step owns. */
const RUN_KNOBS = {
  seed: { default: 1, what: "the plan's seed; the same seed gives the same plan" },
  rounds: {
    default: 16,
    what: "steps on the main conversation, at least; the required ones below count toward it",
  },
  parallel: {
    default: 2,
    what: "background conversations talking through the gateway at the same time",
  },
  turns: { default: 3, what: "turns each background conversation takes" },
  followers: {
    default: 2,
    what: "other clients following every conversation's events, view and list, stopping and following again as they go",
  },
  issueComments: {
    default: 3,
    what: "person comments sent in the same tick as each issue step's hand-off (the first one 16 KiB)",
  },
}

/**
 * Each planned step, from its file: its kind, the number that counts it, and
 * its place. `shuffled` steps are added in that order before the seeded
 * shuffle; `after` steps follow it in that order, so a new one never
 * reshuffles what an existing seed plays. Equal places go by kind.
 */
const PLANNED = Object.entries(stepPlans)
  .filter(([, plan]) => plan)
  .map(([kind, plan]) => {
    const places = ["shuffled", "after"].filter((place) => Number.isFinite(plan[place]))
    if (places.length !== 1)
      throw new Error(`stress-steps/${kind}.mjs: plan needs one of shuffled or after`)
    if (Object.hasOwn(RUN_KNOBS, plan.knob))
      throw new Error(`stress-steps/${kind}.mjs: ${plan.knob} is a run-wide number`)
    return { kind, ...plan, place: places[0], order: plan[places[0]] }
  })
  .sort((a, b) => a.order - b.order || (a.kind < b.kind ? -1 : a.kind > b.kind ? 1 : 0))

const owners = new Map()
for (const step of PLANNED) {
  if (owners.has(step.knob))
    throw new Error(
      `${step.knob} is counted by both ${owners.get(step.knob)} and ${step.kind}`,
    )
  owners.set(step.knob, step.kind)
}
const byKind = new Map(PLANNED.map((step) => [step.kind, step]))

/** Every number the check takes: its default, and what it counts. */
export const KNOBS = {
  ...RUN_KNOBS,
  ...Object.fromEntries(
    PLANNED.map((step) => [step.knob, { default: step.default, what: step.what }]),
  ),
}

/** The numbers, from flags, then `NESSA_STRESS_*`, then the defaults. A bad one throws. */
export function knobsFrom(options = {}, env = process.env) {
  const knobs = {}
  for (const [name, knob] of Object.entries(KNOBS)) {
    const raw = options[name] ?? env[`NESSA_STRESS_${name.toUpperCase()}`]
    const value = raw === undefined || raw === "" ? knob.default : Number(raw)
    if (!Number.isSafeInteger(value) || value < 0)
      throw new Error(`${name} is a whole number, 0 or more: ${JSON.stringify(raw)}`)
    knobs[name] = value
  }
  return knobs
}

const MODES = ["ask", "auto", "full"]

/**
 * The steps on the main conversation, in order. Each required step appears
 * as many times as its number says; `reply` and `permission` fill the rest
 * up to `rounds`. A failed turn is always followed by a reply, since the
 * message after a failure is what broke before, and a switch by a
 * permission turn, since whether the agent asks is how the switch is seen. A mode switch names the mode
 * it picks (never the one in force) and whether it is picked while a turn
 * runs. A restart names its signal: SIGKILL is a crash, SIGTERM a shutdown.
 * A step's file says the rest: `replyAfter` puts a reply after it (a failed
 * turn's, since the message after a failure is what broke before); `asks`
 * switches back to Ask first, when full access is in force (`notFull`, for
 * steps about cards being shown) or whenever it is not Ask (`ask`, for a
 * model change, which every model offers from Ask); `rank` 1 or 2 moves it
 * after every rank below. Model changes are rank 1, after the preset checks
 * that keep their original model. Handoffs are rank 2, last of all.
 */
export function plan(knobs, accessScenario = "full", agent = "claude") {
  if (!["full", "ask-only", "ask-auto"].includes(accessScenario))
    throw new Error(`unknown stress access scenario: ${accessScenario}`)
  const next = random(knobs.seed)
  const pick = (list) => list[Math.floor(next() * list.length)]
  const steps = []
  const made = (place) =>
    PLANNED.filter((step) => step.place === place).flatMap((step) =>
      step.make
        ? step.make(knobs, { agent })
        : Array.from({ length: knobs[step.knob] }, () => ({ kind: step.kind })),
    )
  steps.push(...made("shuffled"))
  while (steps.length < knobs.rounds)
    steps.push({ kind: next() < 0.5 ? "reply" : "permission" })
  // Fisher–Yates, seeded.
  for (let i = steps.length - 1; i > 0; i -= 1) {
    const j = Math.floor(next() * (i + 1))
    ;[steps[i], steps[j]] = [steps[j], steps[i]]
  }
  steps.push(...made("after"))
  const sequence = [0, 1, 2].flatMap((rank) =>
    steps.filter((step) => (byKind.get(step.kind)?.rank ?? 0) === rank),
  )
  let mode = "ask"
  const out = []
  for (const step of sequence) {
    if (step.kind === "switch") {
      const to = pick(MODES.filter((each) => each !== mode))
      const during = next() < 0.5
      if (
        accessScenario === "ask-only" ||
        (accessScenario === "ask-auto" && to === "full")
      )
        out.push({ kind: "refused-access", from: mode, to: "full", during })
      else {
        out.push({ kind: "switch", from: mode, to, during })
        mode = to
      }
    } else if (step.kind === "permission") {
      out.push({ ...step, answer: next() < 0.7 ? "allow" : "deny", mode })
    } else if (byKind.get(step.kind)?.asks) {
      // Steps about cards being shown run where the agent asks (`notFull`);
      // a model change runs from Ask, which every model offers (`ask`).
      const asks = byKind.get(step.kind).asks
      if (mode === "full" || (asks === "ask" && mode !== "ask")) {
        out.push({ kind: "switch", from: mode, to: "ask", during: false })
        mode = "ask"
      }
      out.push({ ...step, answer: next() < 0.7 ? "allow" : "deny", mode })
    } else if (step.kind === "raise") {
      // Where the model offers no Full there is nothing to raise to.
      if (accessScenario !== "full") continue
      // Raised from Ask, where the agent asks; Full afterwards.
      if (mode !== "ask") {
        out.push({ kind: "switch", from: mode, to: "ask", during: false })
        mode = "ask"
      }
      out.push({ ...step, from: "ask", to: "full", mode: "ask" })
      mode = "full"
    } else if (step.kind === "restart") {
      out.push({ kind: "restart", signal: next() < 0.5 ? "SIGKILL" : "SIGTERM" })
    } else {
      out.push(step)
    }
    if (byKind.get(step.kind)?.replyAfter) out.push({ kind: "reply", after: step.kind })
    // Whether the agent asks is how a switch is seen to have reached it.
    if (step.kind === "switch")
      out.push({
        kind: "permission",
        answer: next() < 0.7 ? "allow" : "deny",
        mode,
        after: "switch",
      })
  }
  return out.map((step, index) => ({ index: index + 1, ...step }))
}

/** One line per step, for the log and the pull request summary. */
export function describe(steps) {
  return steps
    .map((step) => {
      const extra =
        step.kind === "switch" || step.kind === "refused-access" || step.kind === "raise"
          ? ` ${step.from}→${step.to}${step.during ? " during a turn" : ""}${step.setup ? " (shard setup)" : ""}`
          : step.kind === "restart"
            ? ` ${step.signal}`
            : step.kind === "long"
              ? ` ${step.turns} turns`
              : step.kind === "providerConversation"
                ? ` ${step.agent}`
                : step.answer
                  ? ` ${step.answer} (${step.mode})`
                  : step.after
                    ? ` after ${step.after}`
                    : ""
      return `${step.index}. ${step.kind}${extra}`
    })
    .join("\n")
}

const MODE_KINDS = new Set(["switch", "raise", "refused-access"])

function kindHash(kind) {
  let hash = 0x811c9dc5
  for (const char of kind) hash = Math.imul(hash ^ char.charCodeAt(0), 0x01000193) >>> 0
  return hash
}

export function parseShard(shard) {
  const match = /^(\d+)\/(\d+)$/.exec(String(shard))
  const index = match ? Number(match[1]) : NaN
  const count = match ? Number(match[2]) : NaN
  if (!(count >= 1 && index >= 1 && index <= count))
    throw new Error(`shard is i/n with 1 <= i <= n: ${JSON.stringify(shard)}`)
  return { index, count }
}

export function shardOf(planned, count) {
  const shards = []
  for (const step of planned) {
    if (step.after && shards.length > 0) shards.push(shards[shards.length - 1])
    else if (
      count === 1 ||
      MODE_KINDS.has(step.kind) ||
      "mode" in step ||
      step.kind === "reply"
    )
      shards.push(1)
    else shards.push(2 + (kindHash(step.kind) % (count - 1)))
  }
  return shards
}

/** Select existing planned steps without changing a single knob or deadline.
 * The unfiltered plan remains the full qualification; a selected run reports
 * its scope explicitly and cannot stand in for the unselected feature checks. */
export function selectedPlan(
  knobs,
  only,
  accessScenario = "full",
  agent = "claude",
  shard,
) {
  const planned = plan(knobs, accessScenario, agent)
  if (shard !== undefined) {
    if (only) throw new Error("--only and --shard select a plan in two ways; pick one")
    const { index, count } = parseShard(shard)
    const shards = shardOf(planned, count)
    const part = []
    let inForce = "ask"
    let current = "ask"
    planned.forEach((step, n) => {
      if (shards[n] === index) {
        if (index > 1 && inForce !== current) {
          part.push({
            index: step.index,
            kind: "switch",
            from: current,
            to: inForce,
            during: false,
            setup: true,
          })
          current = inForce
        }
        part.push(step)
      }
      if (step.kind === "switch" || step.kind === "raise") inForce = step.to
    })
    return part
  }
  if (!only) return planned
  const selected = new Set(
    only
      .split(",")
      .map((name) => name.trim())
      .filter(Boolean),
  )
  const available = new Set(planned.map((step) => step.kind))
  const unknown = [...selected].filter((kind) => !available.has(kind))
  if (selected.size === 0 || unknown.length)
    throw new Error(`No planned stress step matches: ${unknown.join(",") || only}`)
  return planned.filter((step) => selected.has(step.kind))
}
