import type {
  NessaPage,
  WorkflowForm,
  WorkflowGap,
  WorkflowRun,
  WorkflowRunSummary,
  WorkflowSummary,
  WorkflowsListResult,
} from "@nessa/client"

import { openFollows, type Clock } from "./follows"
import { emptyForm } from "./model/form"
import { isGoing } from "./model/run"
import { sameStarts, type Ahead } from "./model/when"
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

type Item = Pick<WorkflowSummary, "workflowId" | "name" | "revision"> & Ahead

type Looking = "for workflows" | "at a run"

export interface DeskState {
  readonly ready: boolean
  readonly items: readonly Item[]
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
  readonly whileLooking?: Looking
}

export type DeskClient = Pick<NessaPage["client"], "workflows" | "sessions">

export interface DeskParts {
  readonly nessa: Pick<NessaPage, "refusal" | "context"> & { readonly client: DeskClient }
  readonly clock: Clock
  readonly newId: () => string
}

const SAVE_AFTER_MS = 350
const TELL_FOR_MS = 5_000

const inOneOrder = (_: string, value: unknown) =>
  typeof value === "object" && value !== null && !Array.isArray(value)
    ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)))
    : value

export const draftItem = ({ workflowId, form, revision }: Opened): Item => ({
  workflowId,
  name: form.name,
  revision,
})

const sameForm = (a: WorkflowForm, b: WorkflowForm) =>
  JSON.stringify(a, inOneOrder) === JSON.stringify(b, inOneOrder)

export function aheadOf({
  items,
  opened,
}: Pick<DeskState, "items" | "opened">): Ahead | undefined {
  const starts = opened?.form.starts
  const kept = items.find(({ workflowId }) => workflowId === opened?.workflowId)
  return starts && kept && sameStarts(starts, kept.starts) ? kept : undefined
}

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
  let leaveList = () => {}
  let leaveRun = () => {}
  let runsOf: { readonly workflowId: string; readonly leave: () => void } | undefined
  let opening = 0
  let bringing = 0
  let arrivals = 0
  let unsure: readonly WorkflowForm[] = []
  let asking = false
  const removing = new Set<string>()
  let knownRuns = new Set<string>()
  const drafts = new Map<string, Opened>()
  let attempt: Attempt | undefined

  const show = (change: Partial<DeskState>) => {
    state = { ...state, ...change }
    state = { ...state, writing: writers.of(state.opened?.workflowId ?? "") }
    for (const hear of [...hearers]) hear()
    followRuns()
  }
  const keepUp = openFollows({ nessa, clock })
  const writers = openWriters({
    nessa,
    clock,
    newId,
    changed: () => show({}),
  })
  const refuse = (cause: unknown) => show({ refused: { code: nessa.refusal(cause) } })
  const isUnsaved = () => state.opened !== undefined && !state.opened.saved
  const showOpened = (workflowId: string, change: Partial<Opened>) => {
    if (state.opened?.workflowId !== workflowId) return
    show({ opened: { ...state.opened, ...change } })
  }

  const showItems = (kept: DeskState["items"]) => {
    const isKept = new Set(kept.map(({ workflowId }) => workflowId))
    const others = [...drafts.values()].filter((each) => !isKept.has(each.workflowId))
    show({ items: [...kept, ...others.map(draftItem)] })
  }

  const lookFailed = (whileLooking: Looking, code: string | undefined) => {
    const { refused } = state
    if (!refused || refused.whileLooking) show({ refused: { code, whileLooking } })
  }
  const lookWorks = (looking: Looking) => {
    if (state.refused?.whileLooking === looking) show({ refused: undefined })
  }

  const watch = (workflowId: string, runId: string) =>
    new Promise<void>((resolve) => {
      leaveRun()
      const told = async (run: WorkflowRun, isLeft: () => boolean) => {
        const known = state.watched
        const isKnown = known?.run.runId === runId
        const form = isKnown
          ? known.form
          : (await workflows.get({ workflowId, runId })).form
        if (!isLeft()) {
          show({ watched: { run, form } })
          lookWorks("at a run")
        }
        resolve()
      }
      const missed = (code: string | undefined) => {
        lookFailed("at a run", code)
        resolve()
      }
      const leave = keepUp((options) => workflows.followRunView(runId, options), {
        told,
        waits: (code) => (code === undefined ? resolve() : missed(code)),
        ended: (cause) => missed(nessa.refusal(cause)),
      })
      leaveRun = () => {
        leave()
        resolve()
      }
    })

  const unwatch = () => leaveRun()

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
      const isNewer = ({ workflowId: id, revision }: DeskState["items"][number]) =>
        id === workflowId && revision > answer.revision
      if (saved && state.items.some(isNewer)) followTheList()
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
    if (over && (state.opened !== over || revision <= over.revision)) return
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
    lookWorks("at a run")
    show({ opened: undefined, watched: undefined, runs: [] })
    if (items[0]) await open(items[0].workflowId)
  }

  const lose = async (workflowId: string, cause: unknown) => {
    const code = nessa.refusal(cause)
    if (code === "workflow_not_found") await close(workflowId)
    show({ refused: { code } })
  }

  const toldRuns = async ({ items: runs }: { readonly items: DeskState["runs"] }) => {
    const { opened } = state
    if (!opened) return
    const isMine = runs.some(({ runId }) => runId === attempt?.runId)
    show({ runs })
    if (state.starting) return
    if (isMine) {
      attempt = undefined
      show({ refused: undefined })
    }
    const [newest] = runs
    const isNew = newest && !knownRuns.has(newest.runId)
    for (const { runId } of runs) knownRuns.add(runId)
    if (isNew && !isGoing(state.watched?.run))
      await watch(opened.workflowId, newest.runId)
  }

  const followRuns = () => {
    const { opened } = state
    const workflowId = opened && opened.revision > 0 ? opened.workflowId : undefined
    if (runsOf?.workflowId === workflowId) return
    runsOf?.leave()
    runsOf = undefined
    if (workflowId === undefined) return
    knownRuns = new Set(state.runs.map(({ runId }) => runId))
    const leave = keepUp((options) => workflows.followRunList(workflowId, options), {
      told: (runs, isLeft) => (isLeft() ? undefined : toldRuns(runs)),
      ended: () => undefined,
    })
    runsOf = { workflowId, leave }
  }

  const showNewest = async (opened: Opened) => {
    const { items } = state
    const { workflowId, revision } = opened
    if (removing.has(workflowId)) return
    const kept = items.find((item) => item.workflowId === workflowId)
    if (!opened.saved || (kept && kept.revision <= revision)) return
    try {
      await arrive(workflowId, opened)
    } catch (cause) {
      if (state.opened !== opened) return
      if (nessa.refusal(cause) !== "workflow_not_found") throw cause
      await lose(workflowId, cause)
    }
  }

  const follow = async () => {
    if (state.opened) await showNewest(state.opened)
    const [first] = state.items
    if (state.opened || !first || bringing > 0) return
    try {
      await bring(first.workflowId)
    } catch (cause) {
      if (nessa.refusal(cause) !== "workflow_not_found") throw cause
    }
  }

  const followTheList = (heard: () => void = () => {}) => {
    leaveList()
    const missed = (code: string | undefined) => {
      lookFailed("for workflows", code)
      show({ ready: true })
      heard()
    }
    leaveList = keepUp((options) => workflows.followList(options), {
      async told({ items }: WorkflowsListResult) {
        showItems(items)
        await follow()
        lookWorks("for workflows")
        if (!state.ready) show({ ready: true })
        heard()
      },
      waits: (code) => {
        if (!state.ready || code !== undefined) missed(code)
      },
      ended: (cause) => missed(nessa.refusal(cause)),
    })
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

  const bring = async (workflowId: string) => {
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
    bringing += 1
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
      if (turn === opening) throw cause
    } finally {
      bringing -= 1
    }
  }

  const open = (workflowId: string) =>
    bring(workflowId).catch((cause: unknown) => {
      refuse(cause)
      if (!state.opened) followTheList()
    })

  const changeRun = async (change: (runId: string) => Promise<unknown>) => {
    const { watched } = state
    if (!watched) return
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
      knownRuns.add(runId)
      const others = state.runs.filter((each) => each.runId !== runId)
      show({ mode: "watch", watched: undefined, runs: [run, ...others] })
    } catch (cause) {
      if (!isOpen()) return false
      if (!state.runs.some((run) => run.runId === runId)) {
        refuse(cause)
        return false
      }
      attempt = undefined
      show({ mode: "watch", watched: undefined })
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
    load: () =>
      new Promise<void>((resolve) => {
        show({ refused: undefined })
        runsOf?.leave()
        runsOf = undefined
        followRuns()
        const { opened, watched } = state
        if (opened && watched) void watch(opened.workflowId, watched.run.runId)
        followTheList(resolve)
      }),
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
    turnOn() {
      const { opened } = state
      if (opened) changeForm({ ...opened.form }, opened.past)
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
      removing.add(workflowId)
      try {
        await workflows.delete({ workflowId })
        removing.delete(workflowId)
        await close(workflowId)
      } catch (cause) {
        removing.delete(workflowId)
        refuse(cause)
        followTheList()
      }
    },
    async start(input: string): Promise<boolean> {
      if (state.starting) return false
      show({ starting: true })
      try {
        return await startOnce(input)
      } finally {
        show({ starting: false })
        if (runsOf) void toldRuns({ items: state.runs })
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
