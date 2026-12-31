import { useSyncExternalStore } from "react"

export type Proof =
  | { readonly by: "command"; readonly what: string; readonly want: string }
  | { readonly by: "file"; readonly what: string }
  | { readonly by: "you" }
  | { readonly by: "second"; readonly what: string }
  | { readonly by: "agent" }

export interface Step {
  readonly id: string
  readonly text: string
  readonly skill?: string
  readonly who?: string
  readonly model?: string
  readonly done: Proof
  readonly beside?: boolean
  readonly ticks: number
  readonly says: string
  readonly tools?: readonly string[]
  readonly out?: string
  readonly missedFirst?: string
  readonly back?: { readonly to: string; readonly most: number }
}

export const freshAgent = "fresh"
export const savedAgents: readonly { readonly id: string; readonly name: string }[] = [
  { id: "bug-hunter", name: "Bug hunter" },
  { id: "release-manager", name: "Release manager" },
  { id: "docs-writer", name: "Docs writer" },
  { id: "support-helper", name: "Support helper" },
]
export interface Model {
  readonly id: string
  readonly name: string
  readonly chat: boolean
}
let models: readonly Model[] = []
export const offerModels = (offered: readonly Model[]) => {
  models = offered
}
const modelName = (id: string | undefined) =>
  models.find((each) => each.id === id)?.name ?? null
export const modelWords = (step: Step) => modelName(step.model)
export const modelsFor = (who: string | undefined): readonly Model[] =>
  models.filter((each) => who !== undefined || each.chat)
export const asWho = (step: Step, who: string | undefined): Partial<Step> => ({
  who,
  model: modelsFor(who).find((each) => each.id === step.model)?.id,
})
export const whoName = (who: string | undefined): string | null =>
  who === undefined
    ? null
    : who === freshAgent
      ? "New agent"
      : `@${savedAgents.find((each) => each.id === who)?.name ?? who}`
export const whoWords = (step: Step): string =>
  [whoName(step.who), modelWords(step)].filter(Boolean).join(", ")

export type StepState =
  "pending" | "in_progress" | "checking" | "done" | "failed" | "skipped"

export interface Went {
  readonly state: StepState
  readonly tries: number
  readonly left: number
  readonly spoke: boolean
  readonly took: number
  readonly proof?: string
  readonly note?: string
}

export type Line =
  | { readonly kind: "you"; readonly text: string; readonly step: string | null }
  | {
      readonly kind: "agent"
      readonly text: string
      readonly step: string | null
      readonly tools?: readonly string[]
    }
  | {
      readonly kind: "mark"
      readonly step: string
      readonly ok: boolean
      readonly text: string
      readonly out?: string
      readonly by: Proof["by"]
    }
  | { readonly kind: "note"; readonly text: string; readonly step: string | null }

export type Phase =
  "draft" | "drafting" | "going" | "limit" | "closed" | "you" | "stuck" | "done"

export interface Run {
  readonly name: string | null
  readonly held: boolean
  readonly every: boolean
  readonly phase: Phase
  readonly steps: readonly Step[]
  readonly went: Readonly<Record<string, Went>>
  readonly log: readonly Line[]
  readonly wait: number
  readonly reply: {
    readonly in: number
    readonly text: string
    readonly then?: readonly Line[]
    readonly change?: string
    readonly add?: Step
    readonly drop?: string
  } | null
  readonly change: string | null
  readonly drafted: boolean
  readonly past: readonly Run[]
  readonly saved: boolean
  readonly seed?: string
  readonly rounds?: Readonly<Record<string, number>>
}

export type Place = "ahead" | "task" | `way:${string}`
export const draftFirst = "Draft steps first"
export const chats: Readonly<Record<string, Place>> = {
  "steps-ahead": "ahead",
  "steps-task": "task",
}
export const placeOf = (sessionId: string): Place | undefined =>
  Object.hasOwn(chats, sessionId) ? chats[sessionId] : undefined

const careful: readonly Step[] = [
  {
    id: "read",
    text: "Read how exports work today",
    done: { by: "file", what: "notes/export.md" },
    ticks: 5,
    tools: [
      "Read src/export/build.ts",
      "Read src/export/send.ts",
      "Searched for exportQueue",
    ],
    says: "An export is built on the server and only then downloaded, so without a connection there is nothing to download. The rows themselves are already on the computer.",
    out: "notes/export.md, 41 lines",
  },
  {
    id: "reports",
    text: "Collect what people reported about it",
    skill: "research",
    done: { by: "file", what: "notes/reports.md" },
    ticks: 6,
    tools: ["Read 14 issues", "Read 3 support threads"],
    says: "Eleven of the 14 reports are the same story: on a train, the export button turns and never ends. Nobody asked for new formats.",
    out: "notes/reports.md, 14 sources",
  },
  {
    id: "offline",
    text: "Try an export with the network off",
    beside: true,
    done: { by: "command", what: "pnpm try:offline export", want: "fails" },
    ticks: 8,
    tools: ["Ran pnpm try:offline export"],
    says: "It waits for 60 seconds and then says nothing at all.",
    out: "1 failed: no file after 60 s",
  },
  {
    id: "plan",
    text: "Write down what will change",
    model: "deep",
    done: { by: "you" },
    ticks: 4,
    says: "I'd build the file on the computer from the rows that are already there, and mark it “as of 3:12 PM” when it may be behind. The server path stays for exports over 100,000 rows. Two files change, nothing is removed.",
  },
  {
    id: "test",
    text: "Write a test that fails without the change",
    done: { by: "command", what: "pnpm test export", want: "fails" },
    ticks: 5,
    tools: ["Edited export.test.ts +38"],
    says: "Two tests: an export with the network off gives a file, and the file says how old its rows are.",
    out: "2 failed, 31 passed",
  },
  {
    id: "change",
    text: "Build it",
    done: { by: "command", what: "pnpm test export", want: "passes" },
    ticks: 7,
    tools: ["Edited build.ts +64 −9", "Edited send.ts +12 −20"],
    says: "Exports up to 100,000 rows are now built on the computer.",
    missedFirst: "1 failed: the file doesn't say how old its rows are",
    out: "33 passed",
  },
  {
    id: "second",
    text: "Review by another agent",
    who: "fresh",
    model: "outside",
    skill: "code-review",
    done: { by: "second", what: "Another agent" },
    back: { to: "change", most: 3 },
    missedFirst: "1 found: a file name with a slash in it",
    ticks: 6,
    says: "Another agent read the change without my notes.",
    out: "nothing left to fix",
  },
  {
    id: "pr",
    text: "Open a pull request",
    done: { by: "command", what: "gh pr view", want: "finds it" },
    ticks: 4,
    tools: ["Ran gh pr create"],
    says: "The pull request is open, with the two tests and a note about large exports.",
    out: "#412 is open",
  },
]

const bug: readonly Step[] = [
  {
    id: "see",
    text: "Make it go wrong here too",
    done: { by: "command", what: "pnpm test", want: "fails" },
    ticks: 5,
    says: "It goes wrong here too, every time.",
    out: "1 failed",
  },
  {
    id: "why",
    text: "Say why it goes wrong",
    done: { by: "you" },
    ticks: 5,
    says: "The request is made before the connection is checked, so it waits for an answer that can't come.",
  },
  {
    id: "fix",
    text: "Fix it",
    done: { by: "command", what: "pnpm test", want: "passes" },
    ticks: 6,
    says: "The connection is checked first now.",
    out: "34 passed",
  },
  {
    id: "look",
    text: "Get a second look from another agent",
    who: "fresh",
    skill: "code-review",
    done: { by: "second", what: "Another agent" },
    ticks: 5,
    says: "Another agent found nothing to change.",
    out: "nothing open",
  },
]

const answer: readonly Step[] = [
  {
    id: "find",
    text: "Look it up in at least three places",
    skill: "research",
    done: { by: "file", what: "notes/sources.md" },
    ticks: 6,
    says: "I found five places that say something about it. Two of them only repeat a third one, so I left those out.",
    out: "notes/sources.md, 3 sources",
  },
  {
    id: "against",
    text: "Look for what speaks against it",
    done: { by: "agent" },
    ticks: 5,
    says: "One source disagrees, because it measured with very small files.",
  },
  {
    id: "write",
    text: "Write the answer with its sources",
    done: { by: "second", what: "Another agent" },
    ticks: 4,
    says: "The answer is written, and each claim names its source.",
    out: "every claim has a source",
  },
]

const generic: readonly Step[] = [
  {
    id: "g-look",
    text: "Look at how it is now",
    done: { by: "file", what: "notes/now.md" },
    ticks: 5,
    says: "I looked at how it is now and wrote it down.",
    out: "notes/now.md, 22 lines",
  },
  {
    id: "g-plan",
    text: "Write down what will change",
    done: { by: "you" },
    ticks: 4,
    says: "This is what I would change, and what I would leave as it is.",
  },
  {
    id: "g-do",
    text: "Build it",
    done: { by: "command", what: "pnpm test", want: "passes" },
    ticks: 6,
    says: "The change is made.",
    out: "33 passed",
  },
  {
    id: "g-second",
    text: "Get a second look from another agent",
    who: "fresh",
    skill: "code-review",
    done: { by: "second", what: "Another agent" },
    ticks: 5,
    says: "Another agent read the change without my notes and found nothing to fix.",
    out: "nothing open",
  },
]
const doneFor = (text: string): Proof =>
  /\b(ask|show) me\b/i.test(text)
    ? { by: "you" }
    : /\b(review|second look)\b/i.test(text)
      ? { by: "second", what: "Another agent" }
      : /\btests?\b/i.test(text)
        ? { by: "command", what: "pnpm test", want: "passes" }
        : { by: "agent" }
const spelled = (words: string): readonly Step[] =>
  words
    .replace(/^[^:]*:/, "")
    .split(/,|;|\bthen\b/i)
    .map((part) => asStep(part.trim()))
    .filter((part) => part.length > 2)
    .map((text, at) => ({
      id: `said-${at}`,
      text,
      done: doneFor(text),
      ticks: 5,
      says: "This part is done.",
    }))
export const stepsFor = (words: string): readonly Step[] => {
  if (/export/i.test(words)) return careful
  const said = spelled(words)
  return said.length > 2 ? said : generic
}

export interface Block {
  readonly name: string
  readonly step: Omit<Step, "id">
}
const shipped: readonly Block[] = [
  {
    text: "Look into it first",
    done: { by: "agent" },
    ticks: 5,
    says: "I looked into it and know where to start.",
  } as const,
  {
    text: "Ask me before going on",
    done: { by: "you" },
    ticks: 3,
    says: "This is what I have so far, and what I would do next.",
  } as const,
  {
    text: "Review by another agent",
    who: "fresh",
    done: { by: "second", what: "Another agent" },
    ticks: 5,
    says: "Another agent looked at it without my notes.",
    out: "nothing left to fix",
  } as const,
].map((step) => ({ name: step.text, step }))
let kept: readonly Block[] = []
const asBlock = (step: Step): Block => {
  const { id: _, beside: _b, back: _k, missedFirst: _m, ...rest } = step
  return { name: step.text, step: rest }
}
export const blocksFor = (place: Place): readonly Block[] => {
  const taken = new Set(runAt(place).steps.map((step) => step.text))
  const inFlows = flows
    .filter((flow) => flowPlace(flow.id) !== place)
    .flatMap((flow) => runAt(flowPlace(flow.id)).steps)
  const shared = inFlows.filter(
    (step, at) => inFlows.findIndex((each) => each.text === step.text) < at,
  )
  return [...kept, ...shared.map(asBlock), ...shipped].filter((block) => {
    if (!block.name.trim() || taken.has(block.name)) return false
    taken.add(block.name)
    return true
  })
}
export const keepBlock = (step: Step) => {
  if (!step.text.trim() || kept.some((each) => each.name === step.text)) return
  kept = [asBlock(step), ...kept]
  listeners.forEach((each) => each())
}

const fresh = (): Went => ({ state: "pending", tries: 0, left: 0, spoke: false, took: 0 })
const blank = (steps: readonly Step[], name: string | null): Run => ({
  name,
  held: true,
  every: false,
  phase: "draft",
  steps,
  went: {},
  log: [],
  wait: 0,
  reply: null,
  change: null,
  drafted: false,
  past: [],
  saved: false,
})
const start: Record<string, Run> = {
  ahead: blank([], draftFirst),
  task: blank([], draftFirst),
}
let all: Record<string, Run> = { ...start }
const empty = blank([], null)
const runAt = (place: Place): Run =>
  (Object.hasOwn(all, place) ? all[place] : undefined) ?? empty
const listeners = new Set<() => void>()
const put = (place: Place, next: Run) => {
  if (next === runAt(place)) return
  all = { ...all, [place]: next }
  listeners.forEach((each) => each())
}
export const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}
export const useRun = (place: Place): Run =>
  useSyncExternalStore(subscribe, () => runAt(place))
export const runOf = (place: Place) => runAt(place)

export const wentOf = (run: Run, step: Step): Went =>
  Object.hasOwn(run.went, step.id) ? (run.went[step.id] ?? fresh()) : fresh()
const settled = (state: StepState) => state === "done" || state === "skipped"

export function groups(steps: readonly Step[]): readonly (readonly Step[])[] {
  const out: Step[][] = []
  for (const step of steps) {
    const last = out.at(-1)
    if (step.beside && last) last.push(step)
    else out.push([step])
  }
  return out
}
export const current = (run: Run) =>
  groups(run.steps).find((group) =>
    group.some((step) => !settled(wentOf(run, step).state)),
  ) ?? []
export const settledCount = (run: Run) =>
  run.steps.filter((step) => settled(wentOf(run, step).state)).length
export const openStep = (run: Run) =>
  current(run).find((step) => !settled(wentOf(run, step).state))
export const numberOf = (run: Run, id: string) =>
  run.steps.findIndex((step) => step.id === id) + 1

export function proofWords(done: Proof): string {
  if (done.by === "command") {
    const fails = done.want === "fails"
    if (/\btest\b/.test(done.what)) return fails ? "Tests fail first" : "Tests pass"
    if (/\bpr\b/.test(done.what)) return "The pull request is open"
    return fails ? "It fails" : "A check passes"
  }
  if (done.by === "file")
    return done.what.endsWith(".md") ? "Notes are written" : "The file is there"
  if (done.by === "you") return "You say yes"
  if (done.by === "second") return "Another agent agrees"
  return "The agent says so"
}
export function exactWords(done: Proof): string {
  if (done.by === "command") return `${done.what} ${done.want}`
  return done.by === "file" ? `${done.what} is there` : proofWords(done)
}

const say = (run: Run, line: Line): Run => ({ ...run, log: [...run.log, line] })
const set = (run: Run, id: string, change: Partial<Went>): Run => ({
  ...run,
  went: { ...run.went, [id]: { ...(run.went[id] ?? fresh()), ...change } },
})

function checked(run: Run, step: Step, went: Went): Run {
  const { done } = step
  if (!run.held || done.by === "agent")
    return say(set(run, step.id, { state: "done", proof: "The agent says it is done" }), {
      kind: "mark",
      step: step.id,
      ok: true,
      by: "agent",
      text: step.text,
    })
  if (done.by === "you")
    return { ...set(run, step.id, { state: "checking" }), phase: "you" }
  const round = run.rounds?.[step.id] ?? 1
  if (step.back && step.missedFirst && round === 1) {
    const from = run.steps.findIndex((each) => each.id === step.back?.to)
    const to = run.steps.indexOf(step)
    const again = { ...run.went }
    for (const each of run.steps.slice(from, to + 1)) again[each.id] = fresh()
    const told = say(run, {
      kind: "mark",
      step: step.id,
      ok: false,
      by: done.by,
      text: proofWords(done),
      out: step.missedFirst,
    })
    return say(
      { ...told, went: again, rounds: { ...run.rounds, [step.id]: 2 } },
      {
        kind: "note",
        step: step.back.to,
        text: `The review found something, so it is back at step ${from + 1}. Round 2 of ${step.back.most}.`,
      },
    )
  }
  if (!step.back && step.missedFirst && went.tries === 1 && !run.rounds)
    return say(
      set(run, step.id, {
        state: "in_progress",
        tries: 2,
        left: 5,
        spoke: true,
        note: step.missedFirst,
      }),
      {
        kind: "mark",
        step: step.id,
        ok: false,
        by: done.by,
        text: proofWords(done),
        out: step.missedFirst,
      },
    )
  return say(
    set(run, step.id, {
      state: "done",
      proof: step.out ?? proofWords(done),
      note: undefined,
    }),
    {
      kind: "mark",
      step: step.id,
      ok: true,
      by: done.by,
      text: proofWords(done),
      ...(step.out ? { out: step.out } : {}),
    },
  )
}

function answered(run: Run, reply: NonNullable<Run["reply"]>): Run {
  let next = say(
    { ...run, reply: null },
    {
      kind: "agent",
      text: reply.text,
      step: run.phase === "draft" ? null : (openStep(run)?.id ?? null),
    },
  )
  for (const line of reply.then ?? []) next = say(next, line)
  if (reply.change) next = { ...next, change: reply.change }
  if (reply.drop)
    next = { ...next, steps: next.steps.filter((step) => step.id !== reply.drop) }
  if (reply.add)
    next = {
      ...next,
      steps: [...next.steps.slice(0, -1), reply.add, ...next.steps.slice(-1)],
    }
  return next
}

function tick(run: Run): Run {
  let next = run
  if (next.reply) {
    next =
      next.reply.in > 0
        ? { ...next, reply: { ...next.reply, in: next.reply.in - 1 } }
        : answered(next, next.reply)
    return next
  }
  if (next.phase === "drafting") {
    if (next.wait > 1) return { ...next, wait: next.wait - 1 }
    const words =
      next.log.filter((line) => line.kind === "you").at(-1)?.text ?? next.seed ?? ""
    const drafted = {
      ...next,
      phase: "draft" as const,
      wait: 0,
      drafted: true,
      steps: stepsFor(words),
    }
    return say(drafted, {
      kind: "agent",
      step: null,
      text: next.steps.length
        ? ""
        : /export/i.test(words)
          ? "I started from “Plan, build, review”, which this project uses for its tasks. Nothing has started yet. Tell me what to change, or change it yourself."
          : "This is how I'd go about it. Nothing has started yet. Tell me what to change, or change it yourself.",
    })
  }
  if (next.phase === "limit" || next.phase === "closed") {
    if (next.wait > 1) return { ...next, wait: next.wait - 1 }
    const at = openStep(next)
    return say(
      { ...next, phase: "going", wait: 0 },
      {
        kind: "note",
        step: at?.id ?? null,
        text:
          next.phase === "limit"
            ? `The limit was back at 4:10 PM. Went on at step ${at ? numberOf(next, at.id) : ""}.`
            : `Nessa was closed for two hours. Went on at step ${at ? numberOf(next, at.id) : ""}, nothing was done twice.`,
      },
    )
  }
  if (next.phase !== "going") return next
  const group = current(next)
  if (!group.length) return { ...next, phase: "done" }
  for (const step of group) {
    const went = wentOf(next, step)
    if (settled(went.state)) continue
    if (went.state === "pending")
      next = set(next, step.id, {
        state: "in_progress",
        tries: 1,
        left: next.held ? step.ticks : 3,
      })
    else if (went.state === "checking") next = checked(next, step, went)
    else if (went.left > 0) {
      next = set(next, step.id, { left: went.left - 1, took: went.took + 1 })
      if (!went.spoke && went.left <= 2) {
        next = say(set(next, step.id, { spoke: true }), {
          kind: "agent",
          text: step.says,
          step: step.id,
          ...(step.tools ? { tools: step.tools } : {}),
        })
      }
    } else next = set(next, step.id, { state: "checking" })
  }
  return next
}

if (typeof window !== "undefined")
  window.setInterval(() => {
    for (const place of Object.keys(all) as Place[]) put(place, tick(runAt(place)))
  }, 750)

export const go = (place: Place, held: boolean) => {
  const run = runAt(place)
  if (run.phase === "draft" && run.steps.length)
    put(
      place,
      say(
        { ...run, held, phase: "going" },
        {
          kind: "note",
          step: null,
          text: held
            ? `Nessa keeps to these ${run.steps.length} steps.`
            : "The agent keeps this list by itself. Nothing checks it.",
        },
      ),
    )
}
export const choose = (place: Place, name: string | null) => {
  const way = flows.find((each) => each.name === name)
  const run = runAt(place)
  put(place, {
    ...blank(way ? runAt(flowPlace(way.id)).steps : [], name),
    past: run.phase === "done" ? [...run.past, run] : run.past,
    log: run.phase === "draft" ? run.log : [],
  })
}
let made = 0
const ownStep = (_: number): Step => ({
  id: `own-${++made}`,
  text: "",
  done: { by: "agent" },
  ticks: 5,
  says: "Done, as you asked.",
})
export const changeStep = (place: Place, id: string, change: Partial<Step>) =>
  put(place, {
    ...runAt(place),
    steps: runAt(place).steps.map((step) =>
      step.id === id
        ? {
            ...step,
            ...change,
            ...(change.done ? { out: undefined, missedFirst: undefined } : {}),
          }
        : step,
    ),
  })
export const removeStep = (place: Place, id: string) =>
  setSteps(
    place,
    runAt(place).steps.filter((step) => step.id !== id),
  )
const inOrder = (steps: readonly Step[]): readonly Step[] =>
  steps.map((step, at) => {
    const to = steps.findIndex((each) => each.id === step.back?.to)
    return {
      ...step,
      beside: at > 0 && step.beside === true,
      back: to >= 0 && to < at ? step.back : undefined,
    }
  })
export const placeStep = (place: Place, id: string, index: number) => {
  const { steps } = runAt(place)
  const from = steps.findIndex((step) => step.id === id)
  const moved = steps[from]
  if (!moved || index < 0 || index > steps.length) return
  const rest = steps.filter((step) => step.id !== id)
  const to = index > from ? index - 1 : index
  setSteps(place, [...rest.slice(0, to), moved, ...rest.slice(to)])
}
export const setSteps = (place: Place, steps: readonly Step[]) =>
  put(place, { ...runAt(place), steps: inOrder(steps) })
const written = (words: string): Step => {
  const named = savedAgents.find((each) =>
    words.toLowerCase().includes(`@${each.name.toLowerCase()}`),
  )
  const spoken = named
    ? words.replace(new RegExp(`(\\b(with|by|to)\\s+)?@${named.name}`, "i"), " ")
    : words
  const text = asStep(spoken.replace(/\s+/g, " ").trim())
  const done = doneFor(text)
  return {
    ...ownStep(0),
    text,
    done,
    who: named?.id ?? (done.by === "second" ? freshAgent : undefined),
  }
}
export const addWritten = (place: Place, words: string) =>
  setSteps(place, [...runAt(place).steps, written(words)])
export const revise = (place: Place, words: string): string => {
  const run = runAt(place)
  const drop = dropWords.test(words) ? meant(run, words) : undefined
  if (drop) {
    setSteps(
      place,
      run.steps.filter((step) => step !== drop),
    )
    return `Took out “${drop.text}”.`
  }
  const model = modelsFor(freshAgent).find((each) =>
    words.toLowerCase().includes(each.name.toLowerCase().split(/[ -]/)[0] ?? each.name),
  )
  const agent = savedAgents.find((each) =>
    words.toLowerCase().includes(each.name.toLowerCase()),
  )
  const about = model || agent ? meant(run, words) : undefined
  if (about) {
    const who = agent?.id ?? about.who ?? (model && !model.chat ? freshAgent : undefined)
    const next = { ...about, who, model: model?.id ?? about.model }
    setSteps(
      place,
      run.steps.map((step) => (step === about ? next : step)),
    )
    return `“${about.text}” is now for ${whoWords(next)}.`
  }
  const [what = words, side, where = ""] = words.split(/\b(before|after)\b/i)
  const near = !side
    ? undefined
    : /\blast\b/i.test(where)
      ? run.steps.at(-1)
      : /\bfirst\b/i.test(where)
        ? run.steps[0]
        : meant(run, where)
  const step = written(near ? what : words)
  const at = near
    ? run.steps.indexOf(near) + (side?.toLowerCase() === "after" ? 1 : 0)
    : run.steps.length
  setSteps(place, [...run.steps.slice(0, at), step, ...run.steps.slice(at)])
  return `Added “${step.text}” as step ${at + 1}.`
}
export const setEvery = (place: Place, every: boolean) =>
  put(place, { ...runAt(place), every })
export const save = (place: Place) => put(place, { ...runAt(place), saved: true })

export const answerPlan = (place: Place, yes: boolean) => {
  const run = runAt(place)
  const step = openStep(run)
  if (run.phase !== "you" || !step) return
  put(
    place,
    yes
      ? say(
          {
            ...set(run, step.id, { state: "done", proof: "You said yes" }),
            phase: "going",
          },
          { kind: "mark", step: step.id, ok: true, by: "you", text: "You said yes" },
        )
      : say(
          {
            ...set(run, step.id, {
              state: "in_progress",
              tries: wentOf(run, step).tries + 1,
              left: 4,
              spoke: true,
              note: "You asked for another version",
            }),
            phase: "going",
          },
          {
            kind: "mark",
            step: step.id,
            ok: false,
            by: "you",
            text: "You asked for another version",
          },
        ),
  )
}
export const skip = (place: Place, id: string) => {
  const run = runAt(place)
  put(
    place,
    say(
      {
        ...set(run, id, { state: "skipped", proof: "You skipped this", note: undefined }),
        phase: run.phase === "stuck" || run.phase === "you" ? "going" : run.phase,
      },
      { kind: "note", step: id, text: `You skipped step ${numberOf(run, id)}.` },
    ),
  )
}
export const again = (place: Place, id: string) => {
  const run = runAt(place)
  const from = groups(run.steps).findIndex((group) =>
    group.some((step) => step.id === id),
  )
  const later = groups(run.steps)
    .slice(from + 1)
    .flat()
  const went = { ...run.went, [id]: fresh() }
  for (const step of later) went[step.id] = fresh()
  put(
    place,
    say(
      { ...run, went, phase: "going" },
      {
        kind: "note",
        step: id,
        text: `Went back to step ${numberOf(run, id)}, as you asked.`,
      },
    ),
  )
}

const dropWords = /\b(skip|leave out|without|no need|don't)\b/i
const meant = (run: Run, words: string) => {
  const said = words
    .toLowerCase()
    .split(/[^a-z]+/)
    .filter(
      (word) =>
        word.length > 3 &&
        !["skip", "leave", "without", "this", "time", "step", "need"].includes(word),
    )
  return run.steps.find(
    (step) =>
      wentOf(run, step).state === "pending" &&
      said.some((word) => step.text.toLowerCase().includes(word.slice(0, 5))),
  )
}
const asStep = (words: string) => {
  const plain = words.replace(/^(and |also |then |please )+/i, "").replace(/[.!]+$/, "")
  return plain.charAt(0).toUpperCase() + plain.slice(1)
}

const tellOne = (place: Place, text: string) => {
  const words = text.trim()
  if (!words) return
  let run = runAt(place)
  if (run.phase === "drafting") return
  if (run.phase === "done" && (run.every || run.name === draftFirst))
    run = {
      ...blank(run.name === draftFirst ? [] : run.steps, run.name),
      every: run.every,
      past: [...run.past, run],
    }
  const isNew = run.phase === "draft" && !run.drafted
  run = say(run, {
    kind: "you",
    text: words,
    step: isNew ? null : run.phase === "draft" ? null : (openStep(run)?.id ?? null),
  })
  if (isNew) {
    if (run.name === draftFirst) return put(place, { ...run, phase: "drafting", wait: 4 })
    if (run.steps.some((step) => step.text.trim()))
      return put(place, {
        ...run,
        steps: run.steps.filter((step) => step.text.trim()),
        went: {},
        phase: "going",
        saved: false,
      })
  }
  const drops = dropWords.test(words) ? meant(run, words) : undefined
  if (run.phase === "draft" && run.drafted)
    return put(place, {
      ...run,
      reply: drops
        ? { in: 2, text: `I took out “${drops.text}”.`, drop: drops.id }
        : /\?\s*$/.test(words)
          ? {
              in: 2,
              text: "Yes. Nothing has started yet, so you can still change anything here.",
            }
          : {
              in: 2,
              text: "I put that in as a step of its own.",
              add: { ...ownStep(0), text: asStep(words) },
            },
    })
  const at = openStep(run)
  if (run.phase === "done" || !at || !run.held)
    return put(place, {
      ...run,
      reply: { in: 2, text: "Yes, that works the same in Numbers and Excel." },
    })
  if (drops)
    return put(place, {
      ...run,
      reply: {
        in: 2,
        text: "The steps are yours, so leaving one out needs your press.",
        change: drops.id,
      },
    })
  const back: Line = {
    kind: "note",
    step: at.id,
    text: `Step ${numberOf(run, at.id)} isn't through yet, so the agent goes on with it.`,
  }
  if (/\?\s*$/.test(words))
    return put(place, {
      ...run,
      reply: {
        in: 2,
        text: "Yes, the file opens in both Numbers and Excel, since the format doesn't change.",
        then: [back],
      },
    })
  const proven = run.steps
    .filter(
      (step) =>
        wentOf(run, step).state === "done" &&
        step.done.by === "command" &&
        step.done.want === "passes",
    )
    .at(-1)
  put(place, {
    ...run,
    reply: {
      in: 4,
      text: "Done, that is changed.",
      then: [
        ...(proven
          ? [
              {
                kind: "note" as const,
                step: at.id,
                text: `Files changed after step ${numberOf(run, proven.id)}, so Nessa ran its check again: ${proven.out ?? "still passes"}.`,
              },
            ]
          : []),
        back,
      ],
    },
  })
}
const isBackNote = (line: Line) =>
  line.kind === "note" && line.text.includes("isn't through yet")
export const tell = (place: Place, text: string) => {
  const waiting = runAt(place).reply
  tellOne(place, text)
  const now = runAt(place)
  const { reply } = now
  if (!waiting || !reply || reply === waiting) return
  put(place, {
    ...now,
    reply: {
      ...waiting,
      ...reply,
      in: Math.max(waiting.in, 1),
      text: waiting.text,
      then: [
        ...(waiting.then ?? []).filter((line) => !isBackNote(line)),
        { kind: "agent", step: openStep(now)?.id ?? null, text: reply.text },
        ...(reply.then ?? []),
      ],
    },
  })
}
export const settleChange = (place: Place, yes: boolean) => {
  const run = runAt(place)
  const id = run.change
  if (!id) return
  const at = openStep(run)?.id ?? null
  if (!yes)
    return put(
      place,
      say(
        { ...run, change: null },
        { kind: "note", step: at, text: `Step ${numberOf(run, id)} stays.` },
      ),
    )
  put(
    place,
    say(
      { ...set(run, id, { state: "skipped", proof: "You left this out" }), change: null },
      { kind: "note", step: at, text: `You left out step ${numberOf(run, id)}.` },
    ),
  )
}
export const mine = (place: Place, id: string) => {
  const run = runAt(place)
  const step = run.steps.find((each) => each.id === id)
  if (!step) return
  put(
    place,
    say(
      {
        ...set(run, id, {
          state: "in_progress",
          tries: Math.max(2, wentOf(run, step).tries),
          left: 1,
          spoke: true,
        }),
        phase: "going",
      },
      {
        kind: "note",
        step: id,
        text: `You did step ${numberOf(run, id)} yourself. Nessa checks it the same way.`,
      },
    ),
  )
}
export const addBlock = (place: Place, block: Block) =>
  put(place, {
    ...runAt(place),
    steps: [...runAt(place).steps, { ...block.step, id: `block-${++made}` }],
  })
export let madeTitle: string | null = null
export const adopt = (title: string, taken: boolean) => {
  madeTitle = title
  put("task", {
    ...blank([], draftFirst),
    ...(taken ? { phase: "drafting" as const, wait: 5, seed: title } : {}),
  })
}

export type Event = "change" | "also" | "limit" | "closed" | "ask" | "stuck" | "restart"
export const happen = (place: Place, event: Event) => {
  const run = runAt(place)
  if (event === "restart") return put(place, start[place] ?? empty)
  if (event === "ask") return tell(place, "By the way, does the file open in Excel too?")
  if (event === "change") return tell(place, "Skip the review this time.")
  if (event === "also") return tell(place, "Also rename the button to “Save a copy”.")
  if (run.phase !== "going") return
  const step = openStep(run)
  if (!step) return
  if (event === "stuck")
    return put(
      place,
      say(
        {
          ...set(run, step.id, {
            state: "failed",
            tries: 3,
            note: "Tried three times, and the check still says no",
          }),
          phase: "stuck",
        },
        {
          kind: "mark",
          step: step.id,
          ok: false,
          by: step.done.by,
          text: proofWords(step.done),
          out: "Third try, still not",
        },
      ),
    )
  put(place, { ...run, phase: event, wait: event === "limit" ? 9 : 5 })
}
export const retry = (place: Place) => {
  const run = runAt(place)
  const step = openStep(run)
  if (step)
    put(place, {
      ...set(run, step.id, { state: "in_progress", tries: 4, left: 4, note: undefined }),
      phase: "going",
    })
}

export type Starts = "picked" | "tasks" | "time"
export interface Flow {
  readonly id: string
  readonly name: string
  readonly about: string
  readonly everywhere: boolean
  readonly starts: Starts
  readonly days: readonly number[]
  readonly time: string
  readonly last?: string
  readonly runs: readonly {
    readonly where: string
    readonly kind: "chat" | "task" | "own"
    readonly when: string
    readonly how: string
    readonly ok: boolean
  }[]
}
export const flowPlace = (id: string): Place => `way:${id}`
const morning: readonly Step[] = [
  {
    id: "m-new",
    text: "Read what came in since yesterday",
    done: { by: "file", what: "notes/today.md" },
    ticks: 4,
    says: "Four new reports and one question.",
  },
  {
    id: "m-same",
    text: "Put the ones about the same thing together",
    done: { by: "agent" },
    ticks: 4,
    says: "Two of them are the same.",
  },
  {
    id: "m-task",
    text: "Make a task for each one that needs work",
    done: { by: "you" },
    ticks: 4,
    says: "These three need work.",
  },
]
const general: Readonly<Record<string, Partial<Step>>> = {
  read: { text: "Read how it works today", done: { by: "file", what: "notes/now.md" } },
  test: { done: { by: "command", what: "pnpm test", want: "fails" } },
  change: { done: { by: "command", what: "pnpm test", want: "passes" } },
}
const loop: readonly Step[] = careful
  .filter((step) => step.id !== "offline" && step.id !== "reports")
  .map((step) => ({ ...step, ...(general[step.id] ?? {}) }))
let flows: readonly Flow[] = [
  {
    id: "build",
    name: "Plan, build, review",
    about: "Look first, plan, build, and back until the review is clean",
    everywhere: false,
    starts: "tasks",
    days: [1, 2, 3, 4, 5],
    time: "9:00 AM",
    last: "2 hours ago",
    runs: [
      {
        where: "Keep the window where it was",
        kind: "task",
        when: "2 hours ago",
        how: "6 of 6, the review took 2 rounds",
        ok: true,
      },
      {
        where: "Faster start",
        kind: "chat",
        when: "Yesterday",
        how: "6 of 6",
        ok: true,
      },
      {
        where: "Drag files into a chat",
        kind: "task",
        when: "Monday",
        how: "Stopped at step 5: the review found something 3 times",
        ok: false,
      },
    ],
  },
  {
    id: "morning",
    name: "Morning look at reports",
    about: "What came in, what belongs together, what needs work",
    everywhere: false,
    starts: "time",
    days: [1, 2, 3, 4, 5],
    time: "9:00 AM",
    last: "Today, 9:00 AM",
    runs: [
      {
        where: "Its own chat",
        kind: "own",
        when: "Today, 9:00 AM",
        how: "3 of 3",
        ok: true,
      },
      {
        where: "Its own chat",
        kind: "own",
        when: "Yesterday, 9:00 AM",
        how: "3 of 3",
        ok: true,
      },
    ],
  },
  {
    id: "bug",
    name: "Fix a bug",
    about: "See it fail, say why, fix, second look",
    everywhere: true,
    starts: "picked",
    days: [1, 2, 3, 4, 5],
    time: "9:00 AM",
    last: "Yesterday",
    runs: [
      {
        where: "Paste loses line breaks",
        kind: "chat",
        when: "Yesterday",
        how: "4 of 4",
        ok: true,
      },
    ],
  },
  {
    id: "answer",
    name: "Research an answer",
    about: "Three sources, the other side, then write",
    everywhere: true,
    starts: "picked",
    days: [1, 2, 3, 4, 5],
    time: "9:00 AM",
    runs: [],
  },
]
all = {
  ...all,
  [flowPlace("build")]: blank(loop, null),
  [flowPlace("morning")]: blank(morning, null),
  [flowPlace("bug")]: blank(bug, null),
  [flowPlace("answer")]: blank(answer, null),
}
export const useFlows = () => useSyncExternalStore(subscribe, () => flows)
export const changeFlow = (id: string, change: Partial<Flow>) => {
  flows = flows.map((flow) => {
    if (flow.id === id) return { ...flow, ...change }
    return change.starts === "tasks" && flow.starts === "tasks"
      ? { ...flow, starts: "picked" }
      : flow
  })
  listeners.forEach((each) => each())
}
export const newFlow = (words: string): string => {
  const id = `new-${++made}`
  const name = asStep(words.split(/[.,:;]/)[0] ?? words).slice(0, 48)
  flows = [
    {
      id,
      name,
      about: words,
      everywhere: false,
      starts: "picked",
      days: [1, 2, 3, 4, 5],
      time: "9:00 AM",
      runs: [],
    },
    ...flows,
  ]
  put(flowPlace(id), { ...blank([], null), phase: "drafting", wait: 4, seed: words })
  return id
}
export const removeFlow = (id: string) => {
  flows = flows.filter((flow) => flow.id !== id)
  listeners.forEach((each) => each())
}
export const setBack = (place: Place, id: string, to: string | null) =>
  changeStep(place, id, { back: to ? { to, most: 3 } : undefined })

export type Opening =
  | { readonly kind: "task"; readonly issueId: string; readonly chat: boolean }
  | { readonly kind: "flow"; readonly name: string }
const openers = new Set<(opening: Opening) => void>()
export const onOpening = (listener: (opening: Opening) => void) => {
  openers.add(listener)
  return () => void openers.delete(listener)
}
export const openInMock = (opening: Opening) =>
  openers.forEach((listener) => listener(opening))

const dayNames = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
export const daysWords = (days: readonly number[]): string => {
  const has = (list: readonly number[]) =>
    days.length === list.length && list.every((day) => days.includes(day))
  if (has([1, 2, 3, 4, 5, 6, 7])) return "Every day"
  if (has([1, 2, 3, 4, 5])) return "Weekdays"
  if (has([6, 7])) return "Weekends"
  return [...days]
    .sort((one, other) => one - other)
    .map((day) => dayNames[day - 1])
    .join(", ")
}
export const asTime = (words: string): string | null => {
  const found = /^\s*(\d{1,2})(?:[:.](\d{2}))?\s*(am|pm)?\s*$/i.exec(words)
  if (!found) return null
  const hour = Number(found[1])
  const minute = found[2] ?? "00"
  const half = found[3]?.toUpperCase()
  if (Number(minute) > 59 || hour > 23 || (half && (hour < 1 || hour > 12))) return null
  return `${hour % 12 || 12}:${minute} ${half ?? (hour > 11 ? "PM" : "AM")}`
}
