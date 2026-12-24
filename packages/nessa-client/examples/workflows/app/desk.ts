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

export type Mode = "watch" | "build"

export interface Opened {
  readonly workflowId: string
  readonly revision: number
  readonly form: WorkflowForm
  readonly gaps: readonly WorkflowGap[]
  readonly past: readonly WorkflowForm[]
  readonly saved: boolean
}

export interface Watched {
  readonly run: WorkflowRun
  readonly form: WorkflowForm
}

export interface DeskState {
  readonly ready: boolean
  readonly items: readonly WorkflowSummary[]
  readonly mode: Mode
  readonly opened?: Opened
  readonly runs: readonly WorkflowRunSummary[]
  readonly watched?: Watched
  readonly refused?: { readonly code: string | undefined }
}

export interface Clock {
  readonly after: (ms: number, run: () => void) => () => void
}

export type DeskClient = Pick<NessaPage["client"], "workflows">

export interface DeskParts {
  readonly nessa: Pick<NessaPage, "refusal"> & { readonly client: DeskClient }
  readonly clock: Clock
  readonly newId: () => string
}

const SAVE_AFTER_MS = 350
const LOOK_AFTER_MS = 700
const LOOK_AT_LIST_AFTER_MS = 5_000

export type Desk = ReturnType<typeof openDesk>

export function openDesk({ nessa, clock, newId }: DeskParts) {
  const { workflows } = nessa.client
  const hearers = new Set<() => void>()
  let state: DeskState = { ready: false, items: [], mode: "watch", runs: [] }
  let joins: string | undefined
  let saving: Promise<boolean> | undefined
  let endSaveWait: (() => void) | undefined
  let endLookWait: (() => void) | undefined
  let endListWait: (() => void) | undefined
  let visit = 0

  const show = (change: Partial<DeskState>) => {
    state = { ...state, ...change }
    for (const hear of [...hearers]) hear()
  }
  const refuse = (cause: unknown) => show({ refused: { code: nessa.refusal(cause) } })
  const showOpened = (workflowId: string, change: Partial<Opened>) => {
    if (state.opened?.workflowId !== workflowId) return
    show({ opened: { ...state.opened, ...change } })
  }

  const list = async () => {
    const { items } = await workflows.list()
    show({ items })
  }

  const look = async (workflowId: string, runId: string) => {
    const known = state.watched
    const run = await workflows.getRun({ runId })
    const form =
      known?.run.runId === runId
        ? known.form
        : (await workflows.get({ workflowId, runId })).form
    if (state.opened?.workflowId !== workflowId) return
    show({
      watched: { run, form },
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
        await look(workflowId, runId)
      } catch (cause) {
        if (now === visit) refuse(cause)
      }
      if (now !== visit || !isGoing(state.watched?.run)) return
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
      if (code === "revision_moved") await reopen(workflowId)
      show({ refused: { code } })
      return false
    }
  }

  const save = (): Promise<boolean> => {
    endSaveWait?.()
    endSaveWait = undefined
    saving = (saving ?? Promise.resolve(true)).then(saveOnce)
    return saving
  }

  const reopen = async (workflowId: string) => {
    const { form, gaps, revision } = await workflows.get({ workflowId })
    showOpened(workflowId, { form, gaps, revision, past: [], saved: true })
  }

  const follow = async () => {
    const { opened, items } = state
    const kept = items.find((item) => item.workflowId === opened?.workflowId)
    if (!opened?.saved || !kept || kept.revision <= opened.revision) return
    const { workflowId } = opened
    const { form, gaps, revision } = await workflows.get({ workflowId })
    if (state.opened === opened)
      showOpened(workflowId, { form, gaps, revision, past: [] })
  }

  const changeForm = (form: WorkflowForm, past: readonly WorkflowForm[]) => {
    if (!state.opened) return
    show({ opened: { ...state.opened, form, past, saved: false }, refused: undefined })
    endSaveWait?.()
    endSaveWait = clock.after(SAVE_AFTER_MS, () => void save())
  }

  const open = async (workflowId: string) => {
    unwatch()
    await save()
    joins = undefined
    try {
      const [{ form, gaps, revision }, { items: runs }] = await Promise.all([
        workflows.get({ workflowId }),
        workflows.listRuns({ workflowId }),
      ])
      const opened = { workflowId, form, gaps, revision, past: [], saved: true }
      const mode = form.steps.length < 2 ? "build" : "watch"
      show({ opened, runs, mode, watched: undefined, refused: undefined })
      if (runs[0]) await watch(workflowId, runs[0].runId)
    } catch (cause) {
      refuse(cause)
    }
  }

  const changeRun = async (change: (runId: string) => Promise<unknown>) => {
    const { opened, watched } = state
    if (!opened || !watched) return
    show({ refused: undefined })
    try {
      await change(watched.run.runId)
    } catch (cause) {
      refuse(cause)
    }
    await watch(opened.workflowId, watched.run.runId)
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
          .catch(() => undefined)
        endListWait = clock.after(LOOK_AT_LIST_AFTER_MS, () => void again())
      }
      endListWait = clock.after(LOOK_AT_LIST_AFTER_MS, () => void again())
    },
    open,
    async create(name: string) {
      unwatch()
      await save()
      joins = undefined
      show({
        mode: "build",
        runs: [],
        watched: undefined,
        refused: undefined,
        opened: {
          workflowId: newId(),
          revision: 0,
          form: emptyForm(name),
          gaps: [],
          past: [],
          saved: false,
        },
      })
      await save()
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
      try {
        await workflows.delete({ workflowId })
      } catch (cause) {
        refuse(cause)
        return
      }
      unwatch()
      const items = state.items.filter((item) => item.workflowId !== workflowId)
      show({ items, opened: undefined, watched: undefined, runs: [] })
      if (items[0]) await open(items[0].workflowId)
    },
    async start(input: string): Promise<boolean> {
      if (!(await save()) || !state.opened || state.opened.gaps.length > 0) return false
      const { workflowId, revision: ifRevision } = state.opened
      const runId = newId()
      show({ refused: undefined })
      try {
        const run = await workflows.startRun({
          runId,
          workflowId,
          ifRevision,
          ...(input.trim() ? { inputJson: asJson(input) } : {}),
        })
        if (state.opened?.workflowId !== workflowId) return true
        show({ mode: "watch", watched: undefined, runs: [run, ...state.runs] })
      } catch (cause) {
        refuse(cause)
        return false
      }
      await watch(workflowId, runId)
      return true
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
    return JSON.stringify(JSON.parse(input))
  } catch {
    return JSON.stringify(input.trim())
  }
}
