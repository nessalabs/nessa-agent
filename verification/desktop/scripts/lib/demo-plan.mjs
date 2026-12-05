import { DEMO, DEMO_KINDS } from "../../../../scripts/mcp-test-server/scenarios/demo.mjs"
import { random } from "./seeded-random.mjs"

export const DEMO_AGENTS = ["claude", "codex"]

export const DEMO_SIZES = {
  small: {
    projects: 3,
    chats: [2, 4],
    tasks: [2, 5],
    chatTurns: 2,
    loose: 6,
    longTurns: 60,
  },
  medium: {
    projects: 8,
    chats: [4, 12],
    tasks: [4, 12],
    chatTurns: 3,
    loose: 30,
    longTurns: 300,
  },
  large: {
    projects: 12,
    chats: [6, 20],
    tasks: [6, 18],
    chatTurns: 4,
    loose: 60,
    longTurns: 1000,
  },
  huge: {
    projects: 24,
    chats: [10, 40],
    tasks: [10, 40],
    chatTurns: 4,
    loose: 200,
    longTurns: 10000,
  },
}

const LIMITS = {
  projects: 64,
  chats: 200,
  tasks: 200,
  chatTurns: 64,
  loose: 1000,
  longTurns: Number.POSITIVE_INFINITY,
}

const PROJECT_NAMES = [
  "desktop",
  "gateway",
  "ios",
  "docs",
  "release",
  "design system",
  "issues",
  "infra",
  "sync engine",
  "billing",
  "onboarding",
  "search",
  "telemetry",
  "auth",
  "voice",
  "web window",
]

const SUBJECTS = [
  "the flaky sync test",
  "the session store",
  "the diff viewer",
  "the release script",
  "the sidebar width",
  "the retry backoff",
  "the login card",
  "the tool trace",
  "the cache layer",
  "the queue order",
  "the scroll anchor",
  "the build cache",
]

const TASK_VERBS = ["Ship", "Fix", "Design", "Measure", "Remove", "Add", "Move", "Write"]

const TASK_SUBJECTS = [
  "offline mode for drafts",
  "the onboarding checklist",
  "dark mode in Settings",
  "a retry for failed uploads",
  "the empty state on Home",
  "keyboard reordering of tabs",
  "release notes for 0.3",
  "the crash on wake from sleep",
  "export of a chat as Markdown",
  "rate limits on the relay",
  "the slow first sync",
  "search across projects",
  "the stale badge count",
  "a shortcut sheet",
]

/** How a seeded task stands, and how often: most are open, some done. */
const TASK_STATES = [
  "todo",
  "todo",
  "todo",
  "todo",
  "todo",
  "todo",
  "backlog",
  "backlog",
  "done",
  "done",
  "canceled",
]

const PRIORITIES = ["none", "none", "low", "medium", "medium", "high", "urgent"]

const VERBS = [
  "Fix",
  "Explain",
  "Review",
  "Plan",
  "Refactor",
  "Speed up",
  "Test",
  "Document",
]

export class DemoRefusal extends Error {
  constructor(field, detail) {
    super(`${field}: ${detail}`)
    this.name = "DemoRefusal"
    this.field = field
  }
}

const whole = (field, value, max, min = 0) => {
  if (!Number.isInteger(value) || value < min || value > max)
    throw new DemoRefusal(
      field,
      max === Number.POSITIVE_INFINITY
        ? `a whole number from ${min}, not ${value}`
        : `a whole number from ${min} to ${max}, not ${value}`,
    )
  return value
}

export function demoSpec({
  size = "medium",
  seed = 1,
  agents = DEMO_AGENTS,
  ...overrides
} = {}) {
  if (!Object.hasOwn(DEMO_SIZES, size))
    throw new DemoRefusal("size", `one of ${Object.keys(DEMO_SIZES).join(", ")}`)
  if (!Number.isInteger(seed) || seed < 0 || seed > 0xffffffff)
    throw new DemoRefusal("seed", "a whole number from 0 to 4294967295")
  if (
    !Array.isArray(agents) ||
    agents.length === 0 ||
    new Set(agents).size !== agents.length ||
    agents.some((agent) => !DEMO_AGENTS.includes(agent))
  )
    throw new DemoRefusal("agents", `distinct names from ${DEMO_AGENTS.join(", ")}`)
  const unknown = Object.keys(overrides).filter((key) => !Object.hasOwn(LIMITS, key))
  if (unknown.length > 0) throw new DemoRefusal(unknown[0], "not a demo number")
  const base = DEMO_SIZES[size]
  const chats =
    overrides.chats === undefined
      ? base.chats
      : [whole("chats", overrides.chats, LIMITS.chats), overrides.chats]
  if (chats[0] > chats[1]) throw new DemoRefusal("chats", "a range from low to high")
  const tasks =
    overrides.tasks === undefined
      ? base.tasks
      : [whole("tasks", overrides.tasks, LIMITS.tasks), overrides.tasks]
  return {
    size,
    seed,
    agents: [...agents],
    projects: whole("projects", overrides.projects ?? base.projects, LIMITS.projects),
    chats: [
      whole("chats", chats[0], LIMITS.chats),
      whole("chats", chats[1], LIMITS.chats),
    ],
    tasks: [
      whole("tasks", tasks[0], LIMITS.tasks),
      whole("tasks", tasks[1], LIMITS.tasks),
    ],
    chatTurns: whole(
      "chatTurns",
      overrides.chatTurns ?? base.chatTurns,
      LIMITS.chatTurns,
      1,
    ),
    loose: whole("loose", overrides.loose ?? base.loose, LIMITS.loose),
    longTurns: whole(
      "longTurns",
      overrides.longTurns ?? base.longTurns,
      LIMITS.longTurns,
    ),
  }
}

const pick = (next, list) => list[Math.floor(next() * list.length)]

const between = (next, [low, high]) => low + Math.floor(next() * (high - low + 1))

function shuffledKinds(next) {
  const kinds = [...DEMO_KINDS]
  for (let index = kinds.length - 1; index > 0; index -= 1) {
    const other = Math.floor(next() * (index + 1))
    ;[kinds[index], kinds[other]] = [kinds[other], kinds[index]]
  }
  return kinds
}

export const PASTE_EVERY = 25

export function demoPaste(turn) {
  return Array.from(
    { length: 40 },
    (_, line) =>
      `log ${line}: request ${turn}-${line} took ${(line * 13) % 97} ms on worker ${line % 7}`,
  ).join("\n")
}

function prompts(next, title, count, pastes) {
  const said = []
  let kinds = []
  for (let turn = 1; turn <= count; turn += 1) {
    if (kinds.length === 0) kinds = shuffledKinds(next)
    const kind = kinds.pop()
    const text = `${DEMO[kind]} · ${title} · turn ${turn}`
    said.push({
      kind,
      text: pastes && turn % PASTE_EVERY === 0 ? `${text}\n\n${demoPaste(turn)}` : text,
    })
  }
  return said
}

/**
 * A project's tasks, from a generator of their own so adding them left every
 * chat a seed already gave as it was. Some hold a few sub-tasks.
 */
function tasksOf(next, count) {
  const seen = new Map()
  const named = () => {
    const made = `${pick(next, TASK_VERBS)} ${pick(next, TASK_SUBJECTS)}`
    const times = (seen.get(made) ?? 0) + 1
    seen.set(made, times)
    return times === 1 ? made : `${made} (${times})`
  }
  return Array.from({ length: count }, () => {
    const title = named()
    const subs = next() < 0.25 ? 1 + Math.floor(next() * 3) : 0
    const state = pick(next, TASK_STATES)
    const closed = state === "done" || state === "canceled"
    return {
      title,
      state,
      priority: pick(next, PRIORITIES),
      subs: Array.from({ length: subs }, (_, index) => {
        const done = next() < 0.5
        return {
          title: `${title}: step ${index + 1}`,
          state: closed || done ? "done" : "todo",
        }
      }),
    }
  })
}

export function demoPlan(spec) {
  const tasksNext = random((spec.seed ^ 0x7a5c_3e11) >>> 0)
  const next = random(spec.seed)
  const titles = new Map()
  const title = () => {
    const made = `${pick(next, VERBS)} ${pick(next, SUBJECTS)}`
    const seen = (titles.get(made) ?? 0) + 1
    titles.set(made, seen)
    return seen === 1 ? made : `${made}, part ${seen}`
  }
  const chat = (turns) => {
    const named = title()
    return {
      title: named,
      agent: pick(next, spec.agents),
      prompts: prompts(next, named, turns, false),
    }
  }
  const projects = Array.from({ length: spec.projects }, (_, index) => {
    const name =
      index < PROJECT_NAMES.length
        ? PROJECT_NAMES[index]
        : `${PROJECT_NAMES[index % PROJECT_NAMES.length]} ${Math.floor(index / PROJECT_NAMES.length) + 1}`
    return {
      name,
      agent: spec.agents[index % spec.agents.length],
      tasks: tasksOf(tasksNext, between(tasksNext, spec.tasks)),
      chats: Array.from({ length: between(next, spec.chats) }, () =>
        chat(1 + Math.floor(next() * spec.chatTurns)),
      ),
    }
  })
  const loose = Array.from({ length: spec.loose }, () =>
    chat(1 + Math.floor(next() * spec.chatTurns)),
  )
  const longTitle = "A very long chat"
  const long =
    spec.longTurns > 0
      ? {
          title: longTitle,
          agent: spec.agents[0],
          prompts: prompts(next, longTitle, spec.longTurns, true),
        }
      : null
  return { spec, projects, loose, long }
}

export function demoCounts(plan) {
  const chats = [...plan.projects.flatMap((project) => project.chats), ...plan.loose]
  return {
    projects: plan.projects.length,
    tasks: plan.projects.reduce(
      (sum, project) =>
        sum + project.tasks.reduce((all, task) => all + 1 + task.subs.length, 0),
      0,
    ),
    chats: chats.length + (plan.long ? 1 : 0),
    turns:
      chats.reduce((sum, each) => sum + each.prompts.length, 0) +
      (plan.long?.prompts.length ?? 0),
  }
}
