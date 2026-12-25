import type {
  NessaPage,
  WorkflowForm,
  WorkflowGap,
  WorkflowRun,
  WorkflowRunSummary,
  WorkflowSummary,
} from "@nessa/client"

import { emptyForm } from "./model/form"
import { isGoing } from "./model/run"
import { isTooLong, isWriting, messageOf, type Writing } from "./model/writing"
import { openWriters } from "./writers"

export type Mode = "watch" | "build"

export interface Opened {
  readonly workflowId: string
  readonly revision: number
  readonly form: WorkflowForm
  readonly gaps: readonly WorkflowGap[]
  readonly past: readonly WorkflowForm[]
  readonly saved: boolean
  readonly arrived: number
}

export interface Watched {
  readonly run: WorkflowRun
  readonly form: WorkflowForm
}

export interface DeskState {
  readonly ready: boolean
  readonly items: readonly Pick<WorkflowSummary, "workflowId" | "name" | "revision">[]
  readonly mode: Mode
  readonly opened?: Opened
  readonly runs: readonly WorkflowRunSummary[]
  readonly watched?: Watched
  readonly starting: boolean
  readonly writing?: Writing
  readonly refused?: Refused
}

interface Attempt {
  readonly runId: string
  readonly workflowId: string
  readonly revision: number
  readonly input: string
}

export interface Refused {
  readonly code: string | undefined
  readonly whileLooking?: boolean
}

export interface Clock {
  readonly after: (ms: number, run: () => void) => () => void
}

export type DeskClient = Pick<NessaPage["client"], "workflows" | "sessions">

export interface DeskParts {
  readonly nessa: Pick<NessaPage, "refusal" | "context"> & { readonly client: DeskClient }
  readonly clock: Clock
  readonly newId: () => string
}

const SAVE_AFTER_MS = 350
const LOOK_AFTER_MS = 700
const LOOK_AT_LIST_AFTER_MS = 5_000
const TELL_FOR_MS = 5_000

const inOneOrder = (_: string, value: unknown) =>
  typeof value === "object" && value !== null && !Array.isArray(value)
    ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)))
    : value

const draftItem = ({ workflowId, form, revision }: Opened) => ({
  workflowId,
  name: form.name,
  revision,
})

const sameForm = (a: WorkflowForm, b: WorkflowForm) =>
  JSON.stringify(a, inOneOrder) === JSON.stringify(b, inOneOrder)

export type Desk = ReturnType<typeof openDesk>

export function openDesk({ nessa, clock, newId }: DeskParts) {
  const { workflows } = nessa.client
  const hearers = new Set<() => void>()
  let state: DeskState = {
    ready: false,
    items: [],
    mode: "watch",
    runs: [],
    starting: false,
  }
  let joins: string | undefined
  let saving: Promise<boolean> | undefined
  let endSaveWait: (() => void) | undefined
  let endLookWait: (() => void) | undefined
  let endListWait: (() => void) | undefined
  let visit = 0
  let opening = 0
  let arrivals = 0
  let unsure: readonly WorkflowForm[] = []
  let asking = false
  const drafts = new Map<string, Opened>()
  let attempt: Attempt | undefined

  const show = (change: Partial<DeskState>) => {
    state = { ...state, ...change }
    state = { ...state, writing: writers.of(state.opened?.workflowId ?? "") }
    for (const hear of [...hearers]) hear()
  }
  const writers = openWriters({
    nessa,
    clock,
    newId,
    changed: () => show({}),
    looked: () => list().then(follow),
  })
  const refuse = (cause: unknown) => show({ refused: { code: nessa.refusal(cause) } })
  const isUnsaved = () => state.opened !== undefined && !state.opened.saved
  const showOpened = (workflowId: string, change: Partial<Opened>) => {
    if (state.opened?.workflowId !== workflowId) return
    show({ opened: { ...state.opened, ...change } })
  }

  const list = async () => {
    const { items: kept } = await workflows.list()
    const isKept = new Set(kept.map(({ workflowId }) => workflowId))
    const others = [...drafts.values()].filter((each) => !isKept.has(each.workflowId))
    show({ items: [...kept, ...others.map(draftItem)] })
  }

  const look = async (workflowId: string, runId: string, now: number) => {
    const known = state.watched
    const run = await workflows.getRun({ runId })
    const form =
      known?.run.runId === runId
        ? known.form
        : (await workflows.get({ workflowId, runId })).form
    if (now !== visit) return
    show({
      watched: { run, form },
      refused: state.refused?.whileLooking ? undefined : state.refused,
      runs: state.runs.map((each) =>
        each.runId === runId ? { ...each, standing: run.standing } : each,
      ),
    })
  }

  const watch = (workflowId: string, runId: string) => {
    endLookWait?.()
    const now = ++visit
    const again = async () => {
      try {
        await look(workflowId, runId, now)
      } catch (cause) {
        if (now !== visit) return
        const code = nessa.refusal(cause)
        show({ refused: { code, whileLooking: true } })
        if (code === "workflow_run_not_found") return
      }
      const seen = state.watched?.run
      if (now !== visit || (seen?.runId === runId && !isGoing(seen))) return
      endLookWait = clock.after(LOOK_AFTER_MS, () => void again())
    }
    return again()
  }

  const unwatch = () => {
    visit += 1
    endLookWait?.()
  }

  const saveOnce = async (): Promise<boolean> => {
    const { opened } = state
    if (!opened || opened.saved) return true
    const { workflowId, form, revision: ifRevision } = opened
    try {
      const answer = await workflows.save({ workflowId, form, ifRevision })
      unsure = []
      drafts.delete(workflowId)
      const saved = state.opened?.form === form
      showOpened(workflowId, { ...answer, saved })
      if (state.items.some((item) => item.workflowId === workflowId))
        show({
          items: state.items.map((item) =>
            item.workflowId === workflowId
              ? { ...item, name: form.name, revision: answer.revision }
              : item,
          ),
        })
      else await list().catch(() => undefined)
      return saved || saveOnce()
    } catch (cause) {
      const code = nessa.refusal(cause)
      if (code !== "revision_moved") {
        unsure = [...unsure, form]
        show({ refused: { code } })
        return false
      }
      try {
        if (unsure.length > 0) {
          const kept = await workflows.get({ workflowId })
          const wasSaved = unsure.some((form) => sameForm(kept.form, form))
          unsure = []
          if (wasSaved && kept.revision > ifRevision) {
            const { revision, gaps } = kept
            showOpened(workflowId, { revision, gaps })
            return saveOnce()
          }
        }
        await arrive(workflowId)
        show({ refused: { code } })
      } catch (missing) {
        await lose(workflowId, missing)
      }
      return false
    }
  }

  const save = (): Promise<boolean> => {
    endSaveWait?.()
    endSaveWait = undefined
    saving = (saving ?? Promise.resolve(true)).then(saveOnce)
    return saving
  }

  const arrive = async (workflowId: string, over?: Opened) => {
    const { form, gaps, revision } = await workflows.get({ workflowId })
    if (over && state.opened !== over) return
    arrivals += 1
    const arrived = arrivals
    showOpened(workflowId, { form, gaps, revision, arrived, past: [], saved: true })
  }

  const close = async (workflowId: string) => {
    writers.forget(workflowId)
    drafts.delete(workflowId)
    const items = state.items.filter((item) => item.workflowId !== workflowId)
    show({ items })
    if (state.opened?.workflowId !== workflowId) return
    unwatch()
    show({ opened: undefined, watched: undefined, runs: [] })
    if (items[0]) await open(items[0].workflowId)
  }

  const lose = async (workflowId: string, cause: unknown) => {
    const code = nessa.refusal(cause)
    if (code === "workflow_not_found") await close(workflowId)
    show({ refused: { code } })
  }

  const followRuns = async () => {
    const { opened } = state
    if (!opened || opened.revision === 0) return
    const { workflowId } = opened
    const { items: runs } = await workflows.listRuns({ workflowId })
    if (state.opened?.workflowId !== workflowId || state.starting) return
    if (runs.some(({ runId }) => runId === attempt?.runId)) attempt = undefined
    const known = new Set(state.runs.map(({ runId }) => runId))
    show({ runs })
    const [newest] = runs
    if (newest && !known.has(newest.runId) && !isGoing(state.watched?.run))
      await watch(workflowId, newest.runId)
  }

  const follow = async () => {
    const { opened, items } = state
    if (!opened) {
      if (items[0]) await open(items[0].workflowId)
      return
    }
    const { workflowId, revision } = opened
    const kept = items.find((item) => item.workflowId === workflowId)
    if (!opened.saved || (kept && kept.revision <= revision)) return
    try {
      await arrive(workflowId, opened)
    } catch (cause) {
      if (state.opened === opened) await lose(workflowId, cause)
    }
  }

  const changeForm = (form: WorkflowForm, past: readonly WorkflowForm[]) => {
    if (!state.opened) return
    show({ opened: { ...state.opened, form, past, saved: false }, refused: undefined })
    endSaveWait?.()
    endSaveWait = clock.after(SAVE_AFTER_MS, () => void save())
  }

  const setAside = () => {
    const { opened, refused, items } = state
    if (opened?.revision !== 0 || refused?.code !== "workflow_limit_reached") return false
    const { workflowId, form } = opened
    if (form.steps.length < 2) return true
    drafts.set(workflowId, opened)
    const others = items.filter((item) => item.workflowId !== workflowId)
    show({ items: [...others, draftItem(opened)] })
    return true
  }

  const saveBeforeLeaving = async (turn: number) => {
    while (turn === opening && isUnsaved())
      if (!(await save()) && isUnsaved()) return turn === opening && setAside()
    return turn === opening
  }

  const open = async (workflowId: string) => {
    opening += 1
    const turn = opening
    if (state.opened?.workflowId === workflowId) return
    if (!(await saveBeforeLeaving(turn))) return
    joins = undefined
    const draft = drafts.get(workflowId)
    if (draft) {
      unwatch()
      unsure = []
      arrivals += 1
      const opened = { ...draft, arrived: arrivals }
      show({ opened, runs: [], mode: "build", watched: undefined, refused: undefined })
      await save()
      return
    }
    try {
      const [{ form, gaps, revision }, { items: runs }] = await Promise.all([
        workflows.get({ workflowId }),
        workflows.listRuns({ workflowId }),
      ])
      if (!(await saveBeforeLeaving(turn))) return
      unwatch()
      unsure = []
      arrivals += 1
      const arrived = arrivals
      const opened = { workflowId, form, gaps, revision, arrived, past: [], saved: true }
      const mode = form.steps.length < 2 ? "build" : "watch"
      show({ opened, runs, mode, watched: undefined, refused: undefined })
      void writers.find(workflowId).catch(() => undefined)
      if (runs[0]) await watch(workflowId, runs[0].runId)
    } catch (cause) {
      if (turn === opening) refuse(cause)
    }
  }

  const changeRun = async (change: (runId: string) => Promise<unknown>) => {
    const { opened, watched } = state
    if (!opened || !watched) return
    const { runId } = watched.run
    const isWatched = () => state.watched?.run.runId === runId
    show({ refused: undefined })
    try {
      await change(runId)
    } catch (cause) {
      if (isWatched()) {
        const refused = { code: nessa.refusal(cause) }
        show({ refused })
        clock.after(TELL_FOR_MS, () => {
          if (state.refused === refused) show({ refused: undefined })
        })
      }
    }
    if (isWatched()) await watch(opened.workflowId, runId)
  }

  const startOnce = async (input: string): Promise<boolean> => {
    if (!(await save()) || !state.opened || state.opened.gaps.length > 0) return false
    const { workflowId, revision: ifRevision } = state.opened
    const isOpen = () => state.opened?.workflowId === workflowId
    const isAgain =
      attempt?.workflowId === workflowId &&
      attempt.revision === ifRevision &&
      attempt.input === input
    const runId = isAgain && attempt ? attempt.runId : newId()
    attempt = { runId, workflowId, revision: ifRevision, input }
    show({ refused: undefined })
    try {
      const run = await workflows.startRun({
        runId,
        workflowId,
        ifRevision,
        ...(input.trim() ? { inputJson: asJson(input) } : {}),
      })
      attempt = undefined
      if (!isOpen()) return true
      const others = state.runs.filter((each) => each.runId !== runId)
      show({ mode: "watch", watched: undefined, runs: [run, ...others] })
    } catch (cause) {
      if (isOpen()) refuse(cause)
      return false
    }
    await watch(workflowId, runId)
    return true
  }

  const create = async (name: string): Promise<string | undefined> => {
    opening += 1
    if (!(await saveBeforeLeaving(opening))) return undefined
    const workflowId = newId()
    unwatch()
    unsure = []
    arrivals += 1
    joins = undefined
    show({
      mode: "build",
      runs: [],
      watched: undefined,
      refused: undefined,
      opened: {
        workflowId,
        revision: 0,
        form: emptyForm(name),
        gaps: [],
        past: [],
        saved: false,
        arrived: arrivals,
      },
    })
    await save()
    return workflowId
  }

  return {
    state: () => state,
    hear(handler: () => void) {
      const seat = () => handler()
      hearers.add(seat)
      return () => {
        hearers.delete(seat)
      }
    },
    async load() {
      endListWait?.()
      show({ refused: undefined })
      try {
        await list()
        const [first] = state.items
        if (first && !state.opened) await open(first.workflowId)
      } catch (cause) {
        refuse(cause)
      }
      show({ ready: true })
      const again = async () => {
        await list()
          .then(follow)
          .then(followRuns)
          .catch(() => undefined)
        endListWait = clock.after(LOOK_AT_LIST_AFTER_MS, () => void again())
      }
      endListWait = clock.after(LOOK_AT_LIST_AFTER_MS, () => void again())
    },
    open,
    create,
    async ask(words: string, workflowId = state.opened?.workflowId): Promise<boolean> {
      const text = words.trim()
      const isOpen = () => state.opened?.workflowId === workflowId
      if (text === "" || !isOpen() || asking || isWriting(state.writing)) return false
      asking = true
      try {
        if (!(await save()) || !isOpen() || workflowId === undefined) return false
        const name = state.opened?.form.name ?? ""
        if (isTooLong(messageOf(text, workflowId, name))) {
          show({ refused: { code: "message_too_long" } })
          return false
        }
        show({ mode: "build", refused: undefined })
        return await writers.ask(workflowId, name, text)
      } catch (cause) {
        if (isOpen()) refuse(cause)
        return false
      } finally {
        asking = false
      }
    },
    async findWriter() {
      const { opened } = state
      if (opened) await writers.find(opened.workflowId).catch(() => undefined)
    },
    setMode(mode: Mode) {
      joins = undefined
      show({ mode, refused: undefined })
    },
    edit(form: WorkflowForm, as?: string) {
      const { opened } = state
      if (!opened || form === opened.form) return
      const past =
        as !== undefined && as === joins ? opened.past : [...opened.past, opened.form]
      joins = as
      changeForm(form, past)
    },
    endEdit() {
      joins = undefined
    },
    undo() {
      const { opened } = state
      const before = opened?.past.at(-1)
      if (!opened || !before) return
      joins = undefined
      changeForm(before, opened.past.slice(0, -1))
    },
    save,
    async remove() {
      const { opened } = state
      if (!opened) return
      const { workflowId } = opened
      await save()
      if (state.opened?.workflowId === workflowId && state.opened.revision === 0) {
        show({ opened: { ...state.opened, saved: true } })
        await close(workflowId)
        return
      }
      try {
        await workflows.delete({ workflowId })
      } catch (cause) {
        refuse(cause)
        return
      }
      await close(workflowId)
    },
    async start(input: string): Promise<boolean> {
      if (state.starting) return false
      show({ starting: true })
      try {
        return await startOnce(input)
      } finally {
        show({ starting: false })
      }
    },
    lookAt(runId: string) {
      if (!state.opened) return Promise.resolve()
      return watch(state.opened.workflowId, runId)
    },
    answer(stepId: string, yes: boolean) {
      return changeRun((runId) => workflows.answerRun({ runId, stepId, yes }))
    },
    stop() {
      return changeRun((runId) => workflows.stopRun({ runId }))
    },
    retry() {
      return changeRun((runId) => workflows.retryRun({ runId }))
    },
    async whole(runId: string, stepId: string): Promise<string | undefined> {
      try {
        return (await workflows.getRunStep({ runId, stepId })).json
      } catch (cause) {
        refuse(cause)
        return undefined
      }
    },
  }
}

export function asJson(input: string): string {
  try {
    const value: unknown = JSON.parse(input)
    const isRounded = typeof value === "number" && String(value) !== input.trim()
    return JSON.stringify(isRounded ? input.trim() : value)
  } catch {
    return JSON.stringify(input.trim())
  }
}
