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
  readonly done: Proof
  readonly beside?: boolean
  readonly ticks: number
  readonly says: string
  readonly tools?: readonly string[]
  readonly out?: string
  readonly missedFirst?: string
}

export type StepState = "pending" | "in_progress" | "checking" | "done" | "failed" | "skipped"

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
  | { readonly kind: "agent"; readonly text: string; readonly step: string | null; readonly tools?: readonly string[] }
  | { readonly kind: "mark"; readonly step: string; readonly ok: boolean; readonly text: string; readonly out?: string; readonly by: Proof["by"] }
  | { readonly kind: "note"; readonly text: string; readonly step: string | null }

export type Phase = "draft" | "drafting" | "going" | "limit" | "closed" | "you" | "stuck" | "done"

export interface Run {
  readonly name: string | null
  readonly held: boolean
  readonly every: boolean
  readonly phase: Phase
  readonly steps: readonly Step[]
  readonly went: Readonly<Record<string, Went>>
  readonly log: readonly Line[]
  readonly wait: number
  readonly reply: { readonly in: number; readonly text: string; readonly then?: readonly Line[]; readonly change?: string; readonly add?: Step; readonly drop?: string } | null
  readonly change: string | null
  readonly drafted: boolean
  readonly past: readonly Run[]
  readonly saved: boolean
}

export type Place = "plan" | "ahead" | "task" | "made"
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
    tools: ["Read src/export/build.ts", "Read src/export/send.ts", "Searched for exportQueue"],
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
    text: "Make the change",
    done: { by: "command", what: "pnpm test export", want: "passes" },
    ticks: 7,
    tools: ["Edited build.ts +64 −9", "Edited send.ts +12 −20"],
    says: "Exports up to 100,000 rows are now built on the computer.",
    missedFirst: "1 failed: the file doesn't say how old its rows are",
    out: "33 passed",
  },
  {
    id: "second",
    text: "Get a second look from another agent",
    skill: "code-review",
    done: { by: "second", what: "Codex" },
    ticks: 6,
    says: "Codex read the change without my notes. It found one thing, a file name with a slash in it, and I fixed that.",
    out: "1 found, 1 fixed, nothing open",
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
  { id: "see", text: "Make it go wrong here too", done: { by: "command", what: "pnpm test", want: "fails" }, ticks: 5, says: "It goes wrong here too, every time.", out: "1 failed" },
  { id: "why", text: "Say why it goes wrong", done: { by: "you" }, ticks: 5, says: "The request is made before the connection is checked, so it waits for an answer that can't come." },
  { id: "fix", text: "Fix it", done: { by: "command", what: "pnpm test", want: "passes" }, ticks: 6, says: "The connection is checked first now.", out: "34 passed" },
  { id: "look", text: "Get a second look from another agent", skill: "code-review", done: { by: "second", what: "Codex" }, ticks: 5, says: "Codex found nothing to change.", out: "nothing open" },
]

const answer: readonly Step[] = [
  { id: "find", text: "Look it up in at least three places", skill: "research", done: { by: "file", what: "notes/sources.md" }, ticks: 6, says: "I found five places that say something about it. Two of them only repeat a third one, so I left those out.", out: "notes/sources.md, 3 sources" },
  { id: "against", text: "Look for what speaks against it", done: { by: "agent" }, ticks: 5, says: "One source disagrees, because it measured with very small files." },
  { id: "write", text: "Write the answer with its sources", done: { by: "second", what: "Codex" }, ticks: 4, says: "The answer is written, and each claim names its source.", out: "every claim has a source" },
]

export const ways: readonly { readonly name: string; readonly about: string; readonly steps: readonly Step[] }[] = [
  { name: "Careful change", about: "Look first, plan, test, change, second look", steps: careful },
  { name: "Fix a bug", about: "See it fail, say why, fix, second look", steps: bug },
  { name: "Research an answer", about: "Three sources, the other side, then write", steps: answer },
]

const generic: readonly Step[] = [
  { id: "g-look", text: "Look at how it is now", done: { by: "file", what: "notes/now.md" }, ticks: 5, says: "I looked at how it is now and wrote it down.", out: "notes/now.md, 22 lines" },
  { id: "g-plan", text: "Write down what will change", done: { by: "you" }, ticks: 4, says: "This is what I would change, and what I would leave as it is." },
  { id: "g-do", text: "Make the change", done: { by: "command", what: "pnpm test", want: "passes" }, ticks: 6, says: "The change is made.", out: "33 passed" },
  { id: "g-second", text: "Get a second look from another agent", skill: "code-review", done: { by: "second", what: "Codex" }, ticks: 5, says: "Codex read the change without my notes and found nothing to fix.", out: "nothing open" },
]
export const stepsFor = (words: string): readonly Step[] => (/export/i.test(words) ? careful : generic)

const pick = (id: string, text?: string): Omit<Step, "id"> => {
  const { id: _, beside: _b, ...rest } = careful.find((step) => step.id === id) as Step
  return { ...rest, ...(text ? { text } : {}) }
}
export interface Block { readonly name: string; readonly step: Omit<Step, "id"> }
let kept: readonly Block[] = [
  { name: "Look into it first", step: pick("read", "Look into it first") },
  { name: "Ask me before going on", step: pick("plan") },
  { name: "Failing test first", step: pick("test") },
  { name: "Tests pass", step: { ...pick("change"), missedFirst: undefined } },
  { name: "Second look", step: pick("second") },
  { name: "Pull request", step: pick("pr") },
]
export const useBlocks = () => useSyncExternalStore(subscribe, () => kept)
export const keepBlock = (step: Step) => {
  const { id: _, beside: _b, ...rest } = step
  if (!step.text.trim() || kept.some((each) => each.name === step.text)) return
  kept = [...kept, { name: step.text, step: rest }]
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
const start: Record<Place, Run> = {
  plan: blank(careful, null),
  ahead: blank([], draftFirst),
  made: blank([], null),
  task: blank(careful, "Careful change"),
}
let all: Record<Place, Run> = { ...start }
const listeners = new Set<() => void>()
const put = (place: Place, next: Run) => {
  if (next === all[place]) return
  all = { ...all, [place]: next }
  listeners.forEach((each) => each())
}
export const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}
export const useRun = (place: Place): Run => useSyncExternalStore(subscribe, () => all[place])
export const runOf = (place: Place) => all[place]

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
  groups(run.steps).find((group) => group.some((step) => !settled(wentOf(run, step).state))) ?? []
export const settledCount = (run: Run) =>
  run.steps.filter((step) => settled(wentOf(run, step).state)).length
export const openStep = (run: Run) =>
  current(run).find((step) => !settled(wentOf(run, step).state))
export const numberOf = (run: Run, id: string) => run.steps.findIndex((step) => step.id === id) + 1

export function proofWords(done: Proof): string {
  if (done.by === "command") return `${done.what} ${done.want}`
  if (done.by === "file") return `${done.what} is there`
  if (done.by === "you") return "You say yes"
  if (done.by === "second") return `${done.what} says yes`
  return "The agent says so"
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
      kind: "mark", step: step.id, ok: true, by: "agent", text: step.text,
    })
  if (done.by === "you") return { ...set(run, step.id, { state: "checking" }), phase: "you" }
  if (step.missedFirst && went.tries === 1)
    return say(
      set(run, step.id, { state: "in_progress", tries: 2, left: 5, spoke: true, note: step.missedFirst }),
      { kind: "mark", step: step.id, ok: false, by: done.by, text: proofWords(done), out: step.missedFirst },
    )
  return say(set(run, step.id, { state: "done", proof: step.out ?? proofWords(done), note: undefined }), {
    kind: "mark", step: step.id, ok: true, by: done.by, text: proofWords(done), ...(step.out ? { out: step.out } : {}),
  })
}

function answered(run: Run, reply: NonNullable<Run["reply"]>): Run {
  let next = say({ ...run, reply: null }, { kind: "agent", text: reply.text, step: run.phase === "draft" ? null : (openStep(run)?.id ?? null) })
  for (const line of reply.then ?? []) next = say(next, line)
  if (reply.change) next = { ...next, change: reply.change }
  if (reply.drop) next = { ...next, steps: next.steps.filter((step) => step.id !== reply.drop) }
  if (reply.add) next = { ...next, steps: [...next.steps.slice(0, -1), reply.add, ...next.steps.slice(-1)] }
  return next
}

function tick(run: Run, place: Place): Run {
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
    const words = next.log.filter((line) => line.kind === "you").at(-1)?.text ?? ""
    const drafted = { ...next, phase: "draft" as const, wait: 0, drafted: true, steps: stepsFor(words) }
    return place === "made" ? { ...drafted, log: [], drafted: false } : say(drafted, { kind: "agent", step: null, text: "This is how I'd go about it. Nothing has started yet. Tell me what to change, or change it yourself." })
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
      next = set(next, step.id, { state: "in_progress", tries: 1, left: next.held ? step.ticks : 3 })
    else if (went.state === "checking") next = checked(next, step, went)
    else if (went.left > 0) {
      next = set(next, step.id, { left: went.left - 1, took: went.took + 1 })
      if (!went.spoke && went.left <= 2) {
        next = say(set(next, step.id, { spoke: true }), {
          kind: "agent", text: step.says, step: step.id, ...(step.tools ? { tools: step.tools } : {}),
        })
      }
    } else next = set(next, step.id, { state: "checking" })
  }
  return next
}

if (typeof window !== "undefined")
  window.setInterval(() => {
    for (const place of ["plan", "ahead", "task", "made"] as const) put(place, tick(all[place], place))
  }, 750)

export const go = (place: Place, held: boolean) => {
  const run = all[place]
  if (run.phase === "draft" && run.steps.length)
    put(place, say({ ...run, held, phase: "going" }, { kind: "note", step: null, text: held ? `Nessa keeps to these ${run.steps.length} steps.` : "The agent keeps this list by itself. Nothing checks it." }))
}
export const choose = (place: Place, name: string | null) => {
  const way = ways.find((each) => each.name === name)
  const run = all[place]
  put(place, { ...blank(way?.steps ?? [], name), past: run.phase === "done" ? [...run.past, run] : run.past, log: run.phase === "draft" ? run.log : [] })
}
let made = 0
const ownStep = (_: number): Step => ({
  id: `own-${++made}`, text: "", done: { by: "agent" }, ticks: 5, says: "Done, as you asked.",
})
export const addStep = (place: Place) =>
  put(place, { ...all[place], steps: [...all[place].steps, ownStep(all[place].steps.length)] })
export const changeStep = (place: Place, id: string, change: Partial<Step>) =>
  put(place, {
    ...all[place],
    steps: all[place].steps.map((step) =>
      step.id === id ? { ...step, ...change, ...(change.done ? { out: undefined, missedFirst: undefined } : {}) } : step,
    ),
  })
export const removeStep = (place: Place, id: string) =>
  put(place, { ...all[place], steps: all[place].steps.filter((step) => step.id !== id).map((step, at) => (at === 0 && step.beside ? { ...step, beside: false } : step)) })
export const moveStep = (place: Place, id: string, by: -1 | 1) => {
  const steps = [...all[place].steps]
  const at = steps.findIndex((step) => step.id === id)
  const to = at + by
  const here = steps[at]
  const there = steps[to]
  if (!here || !there) return
  steps[at] = there
  steps[to] = here
  put(place, { ...all[place], steps: steps.map((step, index) => (index === 0 ? { ...step, beside: false } : step)) })
}
export const setEvery = (place: Place, every: boolean) => put(place, { ...all[place], every })
export const save = (place: Place) => put(place, { ...all[place], saved: true })

export const answerPlan = (place: Place, yes: boolean) => {
  const run = all[place]
  const step = openStep(run)
  if (run.phase !== "you" || !step) return
  put(
    place,
    yes
      ? say({ ...set(run, step.id, { state: "done", proof: "You said yes" }), phase: "going" }, { kind: "mark", step: step.id, ok: true, by: "you", text: "You said yes" })
      : say({ ...set(run, step.id, { state: "in_progress", tries: wentOf(run, step).tries + 1, left: 4, spoke: true, note: "You asked for another version" }), phase: "going" }, { kind: "mark", step: step.id, ok: false, by: "you", text: "You asked for another version" }),
  )
}
export const skip = (place: Place, id: string) => {
  const run = all[place]
  put(place, say({ ...set(run, id, { state: "skipped", proof: "You skipped this", note: undefined }), phase: run.phase === "stuck" || run.phase === "you" ? "going" : run.phase }, { kind: "note", step: id, text: `You skipped step ${numberOf(run, id)}.` }))
}
export const again = (place: Place, id: string) => {
  const run = all[place]
  const from = groups(run.steps).findIndex((group) => group.some((step) => step.id === id))
  const later = groups(run.steps).slice(from + 1).flat()
  const went = { ...run.went, [id]: fresh() }
  for (const step of later) went[step.id] = fresh()
  put(place, say({ ...run, went, phase: "going" }, { kind: "note", step: id, text: `Went back to step ${numberOf(run, id)}, as you asked.` }))
}

const dropWords = /\b(skip|leave out|without|no need|don't)\b/i
const meant = (run: Run, words: string) => {
  const said = words.toLowerCase().split(/[^a-z]+/).filter((word) => word.length > 3 && !["skip", "leave", "without", "this", "time", "step", "need"].includes(word))
  return run.steps.find((step) => wentOf(run, step).state === "pending" && said.some((word) => step.text.toLowerCase().includes(word)))
}
const asStep = (words: string) => {
  const plain = words.replace(/^(and |also |then |please )+/i, "").replace(/[.!]+$/, "")
  return plain.charAt(0).toUpperCase() + plain.slice(1)
}

export const tell = (place: Place, text: string) => {
  const words = text.trim()
  if (!words) return
  let run = all[place]
  if (run.phase === "drafting") return
  if (place === "ahead" && run.phase === "done" && (run.every || run.name === draftFirst))
    run = { ...blank(run.name === draftFirst ? [] : run.steps, run.name), every: run.every, past: [...run.past, run] }
  const isNew = run.phase === "draft" && !run.drafted
  run = say(run, { kind: "you", text: words, step: isNew ? null : run.phase === "draft" ? null : (openStep(run)?.id ?? null) })
  if (isNew && place === "ahead") {
    if (run.name === draftFirst) return put(place, { ...run, phase: "drafting", wait: 4 })
    if (run.steps.some((step) => step.text.trim()))
      return put(place, { ...run, steps: run.steps.filter((step) => step.text.trim()), went: {}, phase: "going", saved: false })
  }
  const drops = dropWords.test(words) ? meant(run, words) : undefined
  if (run.phase === "draft" && run.drafted)
    return put(place, { ...run, reply: drops
      ? { in: 2, text: `I took out “${drops.text}”.`, drop: drops.id }
      : /\?\s*$/.test(words)
        ? { in: 2, text: "Yes. Nothing has started yet, so you can still change anything here." }
        : { in: 2, text: "I put that in as a step of its own.", add: { ...ownStep(0), text: asStep(words) } } })
  const at = openStep(run)
  if (run.phase === "done" || !at || !run.held)
    return put(place, { ...run, reply: { in: 2, text: "Yes, that works the same in Numbers and Excel." } })
  if (drops)
    return put(place, { ...run, reply: { in: 2, text: "The steps are yours, so leaving one out needs your press.", change: drops.id } })
  const back: Line = { kind: "note", step: at.id, text: `Step ${numberOf(run, at.id)} isn't through yet, so the agent goes on with it.` }
  if (/\?\s*$/.test(words))
    return put(place, { ...run, reply: { in: 2, text: "Yes, the file opens in both Numbers and Excel, since the format doesn't change.", then: [back] } })
  const proven = run.steps.filter((step) => wentOf(run, step).state === "done" && step.done.by === "command" && step.done.want === "passes").at(-1)
  put(place, { ...run, reply: { in: 4, text: "Done, that is changed.", then: [
    ...(proven ? [{ kind: "note" as const, step: at.id, text: `Files changed after step ${numberOf(run, proven.id)}, so Nessa ran its check again: ${proven.out ?? "still passes"}.` }] : []),
    back,
  ] } })
}
export const settleChange = (place: Place, yes: boolean) => {
  const run = all[place]
  const id = run.change
  if (!id) return
  const at = openStep(run)?.id ?? null
  if (!yes) return put(place, say({ ...run, change: null }, { kind: "note", step: at, text: `Step ${numberOf(run, id)} stays.` }))
  put(place, say({ ...set(run, id, { state: "skipped", proof: "You left this out" }), change: null }, { kind: "note", step: at, text: `You left out step ${numberOf(run, id)}.` }))
}
export const mine = (place: Place, id: string) => {
  const run = all[place]
  const step = run.steps.find((each) => each.id === id)
  if (!step) return
  put(place, say({ ...set(run, id, { state: "in_progress", tries: Math.max(2, wentOf(run, step).tries), left: 1, spoke: true }), phase: "going" }, { kind: "note", step: id, text: `You did step ${numberOf(run, id)} yourself. Nessa checks it the same way.` }))
}
export const addBlock = (place: Place, block: Block) =>
  put(place, { ...all[place], steps: [...all[place].steps, { ...block.step, id: `block-${++made}` }] })
export const useWay = (place: Place, name: string) =>
  put(place, { ...all[place], name, steps: ways.find((way) => way.name === name)?.steps ?? [] })
export const draftFor = (place: Place, words: string) =>
  put(place, { ...blank([], null), phase: "drafting", wait: 3, log: [{ kind: "you", text: words, step: null }] })
export let madeTitle: string | null = null
export const adopt = (title: string, begins: boolean) => {
  const steps = all.made.steps.filter((step) => step.text.trim())
  madeTitle = steps.length ? title : null
  put("task", { ...blank(steps, all.made.name), phase: begins && steps.length ? "going" : "draft" })
  put("made", blank([], null))
}

export type Event = "change" | "also" | "limit" | "closed" | "ask" | "stuck" | "restart"
export const happen = (place: Place, event: Event) => {
  const run = all[place]
  if (event === "restart") return put(place, start[place])
  if (event === "ask") return tell(place, "By the way, does the file open in Excel too?")
  if (event === "change") return tell(place, "Skip the second look this time.")
  if (event === "also") return tell(place, "Also rename the button to “Save a copy”.")
  if (run.phase !== "going") return
  const step = openStep(run)
  if (!step) return
  if (event === "stuck")
    return put(place, say({ ...set(run, step.id, { state: "failed", tries: 3, note: "Tried three times, and the check still says no" }), phase: "stuck" }, { kind: "mark", step: step.id, ok: false, by: step.done.by, text: proofWords(step.done), out: "Third try, still not" }))
  put(place, { ...run, phase: event, wait: event === "limit" ? 9 : 5 })
}
export const retry = (place: Place) => {
  const run = all[place]
  const step = openStep(run)
  if (step) put(place, { ...set(run, step.id, { state: "in_progress", tries: 4, left: 4, note: undefined }), phase: "going" })
}
