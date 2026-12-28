import { beforeEach, describe, expect, it } from "vitest"
import type {
  WorkflowForm,
  WorkflowRun,
  WorkflowsGetResult,
  WorkflowsSaveParams,
} from "@nessa/client"

import { aheadOf, asJson, openDesk, type DeskParts } from "./desk"
import { emptyForm, newStep, withStarts, withStep, withStepAfter } from "./model/form"

class Refused extends Error {
  constructor(readonly code: string) {
    super(code)
  }
}

interface FollowOptions {
  readonly signal?: AbortSignal
  readonly onState?: (state: string, code?: string) => void
}

function openFeed() {
  const waiting = new Set<() => void>()
  let told = 0
  const following = new Map<string, number>()
  const count = (what: string, by: number) =>
    following.set(what, (following.get(what) ?? 0) + by)
  const next = (seen: number, signal?: AbortSignal) =>
    new Promise<void>((resolve) => {
      if (seen !== told || signal?.aborted) return resolve()
      waiting.add(resolve)
      signal?.addEventListener("abort", () => resolve())
    })
  return {
    tell() {
      told += 1
      for (const wake of waiting) wake()
      waiting.clear()
    },
    open: () =>
      [...following].flatMap(([what, times]) => Array<string>(times).fill(what)).sort(),
    async *of<Told>(
      what: string,
      read: () => Promise<Told>,
      options: FollowOptions = {},
    ) {
      const { signal, onState } = options
      count(what, 1)
      signal?.addEventListener("abort", () => count(what, -1), { once: true })
      let last: string | undefined
      while (!signal?.aborted) {
        const seen = told
        try {
          const now = await read()
          const text = JSON.stringify(now)
          if (text !== last && !signal?.aborted) yield { start: true, changes: [now] }
          last = text
        } catch (cause) {
          last = undefined
          if (!(cause instanceof Refused) || cause.code !== "unavailable") throw cause
          onState?.("waiting", cause.code)
        }
        await next(seen, signal)
      }
    },
  }
}

const settle = () => new Promise((resolve) => setImmediate(resolve))

function stage() {
  const kept = new Map<string, WorkflowsGetResult>()
  const waits = new Set<{ readonly ms: number; readonly run: () => void }>()
  const saves: WorkflowsSaveParams["form"][] = []
  const calls: string[] = []
  let run: WorkflowRun | undefined
  let refuses: string | undefined
  let holds: Promise<void> | undefined
  let heldGet: { readonly id: string; readonly until: Promise<void> } | undefined
  let looksFail = 0
  let isFull = false
  let loses: string | undefined
  let tellsFirst = false
  const lost = (call: string) => {
    if (!loses || !call.startsWith(loses)) return
    loses = undefined
    throw new Refused("unavailable")
  }
  const told = async (call: string) => {
    calls.push(call)
    const code = refuses
    refuses = undefined
    if (code !== undefined) throw new Refused(code)
  }
  const workflow = (id: string) => {
    const found = kept.get(id)
    if (!found) throw new Refused("workflow_not_found")
    return found
  }
  const feed = openFeed()
  const read = {
    list: async () => {
      await told("list")
      const items = [...kept.values()].map(
        ({ workflowId, form, revision, nextAtMs, off }) => ({
          workflowId,
          name: form.name,
          revision,
          changedAtMs: 1,
          starts: form.starts,
          nextAtMs,
          off,
        }),
      )
      return { items, complete: true }
    },
    runs: async ({ workflowId }: { readonly workflowId: string }) => ({
      items: run?.workflowId === workflowId ? [run] : [],
      complete: true,
    }),
    run: async (runId: string) => {
      if (looksFail > 0) {
        looksFail -= 1
        throw new Refused("unavailable")
      }
      if (run?.runId !== runId) throw new Refused("workflow_run_not_found")
      return run
    },
  }
  const workflows = {
    followList: (options?: FollowOptions) => feed.of("list", read.list, options),
    followRunList: (id: string, options?: FollowOptions) =>
      feed.of(`runs of ${id}`, () => read.runs({ workflowId: id }), options),
    followRunView: (id: string, options?: FollowOptions) =>
      feed.of(`run ${id}`, () => read.run(id), options),
    get: async ({ workflowId }: { readonly workflowId: string }) => {
      if (heldGet?.id === workflowId) await heldGet.until
      lost("get")
      return workflow(workflowId)
    },
    save: async ({
      workflowId,
      form,
      ifRevision,
    }: Omit<WorkflowsSaveParams, "requestId">) => {
      await holds
      await told("save")
      if (isFull && !kept.has(workflowId)) throw new Refused("workflow_limit_reached")
      if ((kept.get(workflowId)?.revision ?? 0) !== ifRevision)
        throw new Refused("revision_moved")
      saves.push(form)
      const revision = ifRevision + 1
      const gaps =
        form.links.length === 0
          ? [{ stepId: "start", missing: "nothing_after_start" as const }]
          : []
      kept.set(workflowId, { workflowId, form, revision, gaps })
      lost("save")
      feed.tell()
      return { revision, gaps }
    },
    delete: async ({ workflowId }: { readonly workflowId: string }) => {
      await told("delete")
      kept.delete(workflowId)
      lost("delete")
      feed.tell()
      return {}
    },
    listRuns: read.runs,
    getRunStep: async () => ({ json: "1" }),
    startRun: async ({
      runId,
      workflowId,
      ifRevision,
      inputJson,
    }: {
      readonly runId: string
      readonly workflowId: string
      readonly ifRevision: number
      readonly inputJson?: string
    }) => {
      await told(`start ${ifRevision} ${inputJson ?? "-"}`)
      run = {
        runId,
        workflowId,
        revision: ifRevision,
        standing: "running",
        tries: 1,
        startedAtMs: 1,
        steps: [{ stepId: "start", standing: "done" }],
      }
      if (tellsFirst) {
        feed.tell()
        await settle()
      }
      lost("start")
      feed.tell()
      return run
    },
    answerRun: ({ stepId, yes }: { readonly stepId: string; readonly yes: boolean }) =>
      told(`answer ${stepId} ${yes}`).then(() => ({})),
    stopRun: () => told("stop").then(() => ({})),
    retryRun: () => told("retry").then(() => ({})),
  }
  let chat: { status: string; text?: string; asks?: boolean } = { status: "running" }
  let answers = true
  const chats = new Set<string>()
  const gone = new Set<string>()
  const sent: { readonly sessionId: string; readonly turnId: string; text: string }[] = []
  const sessions = {
    list: async ({ archived = false }) => {
      lost("chats")
      return {
        items: (archived ? [] : [...chats]).map((sessionId) => ({
          sessionId,
          running: chat.status === "running",
          preview: chat.text ?? null,
        })),
      }
    },
    create: async (made: { readonly projectId: string; readonly sessionId: string }) => {
      await told(`chat in ${made.projectId}`)
      if (gone.has(made.sessionId)) throw new Refused("session_deleted")
      chats.add(made.sessionId)
      return {}
    },
    send: async (message: (typeof sent)[number]) => {
      await holds
      sent.push(message)
      lost("send")
      return {}
    },
    followView: (sessionId: string, options?: FollowOptions) =>
      feed.of("chat", async () => ({ view: await sessions.get({ sessionId }) }), options),
    get: async ({ sessionId }: { readonly sessionId: string }) => {
      await told("look at the chat")
      if (gone.has(sessionId)) throw new Refused("session_deleted")
      const turnId = answers ? sent.at(-1)?.turnId : "before"
      const messages = [{ turnId, status: chat.status }]
      return { messages, pending: [], permissions: chat.asks ? [1] : [], questions: [] }
    },
  }
  let ids = 0
  const parts = {
    nessa: {
      client: { workflows, sessions },
      context: { projectId: "own" },
      refusal: (cause: unknown) => (cause instanceof Refused ? cause.code : undefined),
    },
    clock: {
      after: (ms: number, act: () => void) => {
        const wait = { ms, run: act }
        waits.add(wait)
        return () => {
          waits.delete(wait)
        }
      },
    },
    newId: () => `id${(ids += 1)}`,
  } as unknown as DeskParts
  return {
    desk: openDesk(parts),
    sent,
    again: () => openDesk(parts),
    says: (now: typeof chat) => {
      chat = now
    },
    showsIt: (now: boolean) => {
      answers = now
    },
    deleteChats: () => {
      for (const id of chats) gone.add(id)
      chats.clear()
    },
    follows: feed.open,
    kept,
    saves,
    calls,
    waits,
    pass: async (ms: number) => {
      const due = [...waits].filter((wait) => wait.ms <= ms)
      for (const wait of due) {
        waits.delete(wait)
        wait.run()
      }
      feed.tell()
      await settle()
    },
    refuseNext: (code: string) => {
      refuses = code
    },
    fillUp: () => {
      isFull = true
    },
    makeRoom: () => {
      isFull = false
    },
    tellFirst: () => {
      tellsFirst = true
    },
    loseNext: (call: string) => {
      loses = call
    },
    hold: () => {
      let release = () => {}
      holds = new Promise((resolve) => {
        release = resolve
      })
      return release
    },
    holdGet: (id: string) => {
      let release = () => {}
      const until = new Promise<void>((resolve) => {
        release = resolve
      })
      heldGet = { id, until }
      return release
    },
    failLook: () => {
      looksFail = 1
    },
    setRun: (next: WorkflowRun | undefined) => {
      run = next
    },
    run: () => run,
  }
}

const withAgent = (form: WorkflowForm) =>
  withStepAfter(form, { from: "start" }, newStep(form, "agent"))

let lab: ReturnType<typeof stage>
const form = () => {
  const { opened } = lab.desk.state()
  if (!opened) throw new Error("nothing is open")
  return opened.form
}

beforeEach(async () => {
  lab = stage()
  await lab.desk.load()
  await lab.desk.create("Mine")
})

describe("the desk", () => {
  it("[WORKFLOW-019|test|saves-itself] saves each change after the last, over the one before", async () => {
    expect(lab.desk.state().opened?.gaps).toHaveLength(1)
    lab.desk.edit(withAgent(form()))
    lab.desk.edit(withStep(form(), "agent1", { text: "a" }), "text")
    lab.desk.edit(withStep(form(), "agent1", { text: "ab" }), "text")
    expect(lab.saves).toHaveLength(1)
    await lab.pass(400)
    expect(lab.saves).toHaveLength(2)
    expect(lab.kept.get("id1")?.form).toBe(form())
    expect(lab.desk.state().opened).toMatchObject({ revision: 2, saved: true, gaps: [] })
  })

  it("[WORKFLOW-019|test|changed-while-saving] saves again what changed while it was saving", async () => {
    lab.desk.edit(withAgent(form()))
    const release = lab.hold()
    const saved = lab.desk.save()
    await settle()
    lab.desk.edit(withStep(form(), "agent1", { text: "later" }))
    release()
    expect(await saved).toBe(true)
    expect(lab.kept.get("id1")).toMatchObject({ revision: 3, form: form() })
  })

  it("[WORKFLOW-019|test|changed-elsewhere] shows the newest and says so when another writer was first", async () => {
    const theirs = { ...form(), name: "Theirs" }
    lab.kept.set("id1", { workflowId: "id1", form: theirs, revision: 5, gaps: [] })
    lab.desk.edit(withAgent(form()))
    expect(await lab.desk.save()).toBe(false)
    expect(lab.desk.state()).toMatchObject({
      refused: { code: "revision_moved" },
      opened: { revision: 5, form: theirs, saved: true },
    })
  })

  it("[WORKFLOW-019|test|changed-elsewhere] follows a change by another writer when nothing here is unsaved", async () => {
    await lab.desk.load()
    const theirs = { ...form(), name: "Theirs" }
    lab.kept.set("id1", { workflowId: "id1", form: theirs, revision: 2, gaps: [] })
    await lab.pass(5_000)
    expect(form()).toBe(theirs)
  })

  it("[WORKFLOW-034|test|set-in-the-window] saves when it starts, and tells the next time only for what is saved", async () => {
    await lab.desk.load()
    const starts = { cron: "0 9 * * *", timeZone: "Europe/Oslo" }
    lab.desk.edit(withStarts(form(), starts))
    expect(aheadOf(lab.desk.state())).toBeUndefined()
    await lab.pass(5_000)
    expect(lab.saves.at(-1)?.starts).toEqual(starts)
    const kept = lab.kept.get("id1")
    if (!kept) throw new Error("not saved")
    lab.kept.set("id1", { ...kept, nextAtMs: 90_000 })
    await lab.pass(5_000)
    expect(aheadOf(lab.desk.state())?.nextAtMs).toBe(90_000)
    lab.desk.edit(withStarts(form(), { ...starts, cron: "0 10 * * *" }))
    expect(aheadOf(lab.desk.state())).toBeUndefined()
    lab.desk.edit(withStarts(form(), undefined))
    await lab.pass(5_000)
    expect(lab.saves.at(-1)).not.toHaveProperty("starts")
  })

  it("[WORKFLOW-034|test|off-and-on] turns a schedule on again by saving the same workflow, with nothing to undo", async () => {
    await lab.desk.load()
    lab.desk.edit(withStarts(form(), { cron: "0 9 * * *", timeZone: "Europe/Oslo" }))
    await lab.pass(5_000)
    const kept = lab.kept.get("id1")
    if (!kept) throw new Error("not saved")
    lab.kept.set("id1", { ...kept, off: "failing" })
    await lab.pass(5_000)
    expect(aheadOf(lab.desk.state())?.off).toBe("failing")
    const { past } = lab.desk.state().opened ?? {}
    const saves = lab.saves.length
    lab.desk.turnOn()
    await lab.pass(5_000)
    expect(lab.saves).toHaveLength(saves + 1)
    expect(lab.saves.at(-1)).toEqual(lab.saves.at(-2))
    expect(lab.desk.state().opened).toMatchObject({ saved: true, past })
    expect(aheadOf(lab.desk.state())?.off).toBeUndefined()
  })

  it("[WORKFLOW-019|test|a-save-fails] keeps the change and saves it with the next try", async () => {
    lab.desk.edit(withAgent(form()))
    lab.refuseNext("unavailable")
    expect(await lab.desk.save()).toBe(false)
    expect(lab.desk.state()).toMatchObject({
      refused: { code: "unavailable" },
      opened: { saved: false },
    })
    expect(await lab.desk.save()).toBe(true)
  })

  it("[WORKFLOW-020|test|undo] goes back one change at a time, a typed text as one", async () => {
    const before = form()
    lab.desk.edit(withAgent(form()))
    const added = form()
    lab.desk.edit(withStep(form(), "agent1", { text: "a" }), "text")
    lab.desk.edit(withStep(form(), "agent1", { text: "ab" }), "text")
    lab.desk.undo()
    expect(form()).toBe(added)
    lab.desk.undo()
    expect(form()).toBe(before)
    lab.desk.undo()
    expect(form()).toBe(before)
  })

  it("[WORKFLOW-019|test|run-saves-first] saves before it runs, and doesn't run what misses something", async () => {
    expect(await lab.desk.start("")).toBe(false)
    lab.desk.edit(withAgent(form()))
    expect(await lab.desk.start(" 84 dollars ")).toBe(true)
    expect(lab.calls.filter((call) => call !== "list").slice(-2)).toEqual([
      "save",
      'start 2 "84 dollars"',
    ])
    expect(lab.desk.state()).toMatchObject({
      mode: "watch",
      watched: { run: { standing: "running" } },
    })
  })

  it("[WORKFLOW-021|test|follows-a-run] looks again until the run has ended", async () => {
    lab.desk.edit(withAgent(form()))
    await lab.desk.start("")
    await lab.pass(1_000)
    const run = lab.run()
    if (!run) throw new Error("no run")
    lab.setRun({ ...run, standing: "done" })
    await lab.pass(1_000)
    expect(lab.desk.state().watched?.run.standing).toBe("done")
    expect(lab.desk.state().runs[0]?.standing).toBe("done")
    expect(lab.waits.size).toBe(0)
  })

  it("[WORKFLOW-021|test|answers] sends the answer and shows a refusal of it", async () => {
    lab.desk.edit(withAgent(form()))
    await lab.desk.start("")
    await lab.desk.answer("ask1", true)
    expect(lab.calls.at(-1)).toBe("answer ask1 true")
    lab.refuseNext("workflow_answered")
    await lab.desk.answer("ask1", false)
    expect(lab.desk.state().refused).toEqual({ code: "workflow_answered" })
  })

  it("[WORKFLOW-019|test|delete] deletes one and opens the next", async () => {
    await lab.desk.create("Other")
    await lab.desk.remove()
    expect([...lab.kept.keys()]).toEqual(["id1"])
    expect(lab.desk.state().opened?.workflowId).toBe("id1")
    lab.refuseNext("workflow_running")
    await lab.desk.remove()
    expect(lab.desk.state()).toMatchObject({
      refused: { code: "workflow_running" },
      opened: { workflowId: "id1" },
    })
  })

  it("[WORKFLOW-019|test|not-allowed] says why nothing is shown, and tries again", async () => {
    const other = stage()
    other.refuseNext("not_allowed")
    await other.desk.load()
    expect(other.desk.state()).toMatchObject({
      ready: true,
      refused: { code: "not_allowed" },
    })
    other.kept.set("w", { workflowId: "w", form: emptyForm("W"), revision: 1, gaps: [] })
    await other.desk.load()
    expect(other.desk.state().refused).toBeUndefined()
    expect(other.desk.state().opened?.workflowId).toBe("w")
  })

  it("passes on JSON as it is and anything else as text", () => {
    expect(asJson(' {"a": 1}')).toBe('{"a":1}')
    expect(asJson("Maya, 84")).toBe('"Maya, 84"')
    expect(asJson("84")).toBe("84")
    expect(asJson("9400111899223197428490")).toBe('"9400111899223197428490"')
  })

  it("[WORKFLOW-019|test|a-save-fails] goes on from a save whose answer was lost", async () => {
    lab.desk.edit(withAgent(form()))
    lab.loseNext("save")
    expect(await lab.desk.save()).toBe(false)
    const typed = withStep(form(), "agent1", { text: "a careful text" })
    lab.desk.edit(typed)
    expect(await lab.desk.save()).toBe(true)
    expect(lab.kept.get("id1")).toMatchObject({ revision: 3, form: typed })
    expect(lab.desk.state().refused).toBeUndefined()
  })

  it("[WORKFLOW-019|test|a-save-fails] goes on when a second save fails after a lost answer", async () => {
    lab.desk.edit(withAgent(form()))
    lab.loseNext("save")
    expect(await lab.desk.save()).toBe(false)
    lab.desk.edit(withStep(form(), "agent1", { text: "one" }))
    lab.refuseNext("unavailable")
    expect(await lab.desk.save()).toBe(false)
    const typed = withStep(form(), "agent1", { text: "one and two" })
    lab.desk.edit(typed)
    expect(await lab.desk.save()).toBe(true)
    expect(form()).toBe(typed)
    expect(lab.kept.get("id1")).toMatchObject({ revision: 3, form: typed })
  })

  it("[WORKFLOW-019|test|a-save-fails] keeps what was built while there is no room for it", async () => {
    lab.fillUp()
    await lab.desk.create("Other")
    const built = withAgent(form())
    lab.desk.edit(built)
    await lab.desk.open("id1")
    expect(lab.desk.state().opened?.workflowId).toBe("id1")
    await lab.pass(5_000)
    expect(lab.desk.state().items.map(({ workflowId }) => workflowId)).toEqual([
      "id1",
      "id2",
    ])
    lab.makeRoom()
    await lab.desk.open("id2")
    expect(form()).toBe(built)
    expect(lab.kept.get("id2")?.form).toBe(built)
    expect(lab.desk.state().refused).toBeUndefined()
  })

  it("[WORKFLOW-019|test|a-save-fails] lets go of a new one there is no room for", async () => {
    lab.fillUp()
    await lab.desk.create("Other")
    expect(lab.desk.state().opened?.workflowId).toBe("id2")
    await lab.desk.open("id1")
    expect(lab.desk.state().opened?.workflowId).toBe("id1")
    await lab.desk.create("Another")
    await lab.desk.remove()
    expect(lab.desk.state().opened?.workflowId).toBe("id1")
    expect([...lab.kept.keys()]).toEqual(["id1"])
  })

  it("[WORKFLOW-021|test|one-press-one-run] asks for the same run again when the answer was lost", async () => {
    lab.desk.edit(withAgent(form()))
    lab.loseNext("start")
    expect(await lab.desk.start("")).toBe(false)
    const first = lab.run()?.runId
    expect(await lab.desk.start("")).toBe(true)
    expect(lab.run()?.runId).toBe(first)
  })

  it("[WORKFLOW-021|test|one-press-one-run] shows the run when only the answer was lost", async () => {
    lab.desk.edit(withAgent(form()))
    lab.tellFirst()
    lab.loseNext("start")
    expect(await lab.desk.start("")).toBe(true)
    expect(lab.desk.state().refused).toBeUndefined()
    expect(lab.desk.state()).toMatchObject({
      mode: "watch",
      watched: { run: { runId: lab.run()?.runId } },
    })
  })

  it("[WORKFLOW-021|test|follows-a-run] shows a run whose workflow could not be read at first", async () => {
    lab.desk.edit(withAgent(form()))
    await lab.desk.save()
    lab.loseNext("get")
    await lab.desk.start("")
    expect(lab.desk.state().refused).toEqual({
      code: "unavailable",
      whileLooking: "at a run",
    })
    await lab.pass(1_000)
    expect(lab.desk.state().refused).toBeUndefined()
    expect(lab.desk.state().watched?.run.runId).toBe(lab.run()?.runId)
  })

  it("[WORKFLOW-019|test|changed-elsewhere] shows the newest though it could not be read at first", async () => {
    const kept = lab.kept.get("id1")
    if (!kept) throw new Error("not saved")
    lab.loseNext("get")
    lab.kept.set("id1", { ...kept, form: withAgent(kept.form), revision: 2 })
    await lab.pass(0)
    expect(lab.desk.state().opened?.revision).toBe(1)
    await lab.pass(1_000)
    expect(lab.desk.state().opened?.revision).toBe(2)
  })

  it("[WORKFLOW-019|test|delete] stays deleted when an earlier look is tried again", async () => {
    const kept = lab.kept.get("id1")
    if (!kept) throw new Error("not saved")
    lab.loseNext("get")
    lab.kept.set("id1", { ...kept, revision: 2 })
    await lab.pass(0)
    await lab.desk.remove()
    await settle()
    await lab.pass(1_000)
    expect(lab.desk.state()).toMatchObject({ opened: undefined, items: [] })
    expect(lab.desk.state().refused).toBeUndefined()
  })

  it("[WORKFLOW-026|test|ends] follows a new ask though the last words were still being read", async () => {
    await lab.desk.ask("Ask me first")
    lab.says({ status: "completed", text: "Done." })
    lab.loseNext("chats")
    await lab.pass(0)
    const release = lab.hold()
    const asked = lab.desk.ask("And then tell me")
    await settle()
    await lab.pass(1_000)
    lab.says({ status: "running" })
    release()
    expect(await asked).toBe(true)
    expect(lab.desk.state().writing?.standing).toBe("writing")
    expect(lab.follows()).toContain("chat")
  })

  it("[WORKFLOW-019|test|delete] forgets that a run could not be shown", async () => {
    lab.desk.edit(withAgent(form()))
    lab.failLook()
    await lab.desk.start("")
    await lab.desk.remove()
    await settle()
    expect(lab.desk.state().refused).toBeUndefined()
  })

  it("[WORKFLOW-019|test|deleted-elsewhere] opens the next when the one after a delete is gone", async () => {
    await lab.desk.create("Second")
    await lab.desk.create("Third")
    const release = lab.holdGet("id1")
    const removed = lab.desk.remove()
    await settle()
    lab.kept.delete("id1")
    await lab.pass(0)
    release()
    await removed
    await settle()
    expect(lab.desk.state().opened?.workflowId).toBe("id2")
  })

  it("[WORKFLOW-019|test|deleted-elsewhere] opens the next when the first is gone before it opens", async () => {
    await lab.desk.create("Other")
    const again = lab.again()
    const release = lab.holdGet("id1")
    const loaded = again.load()
    await settle()
    lab.kept.delete("id1")
    release()
    await loaded
    await lab.pass(0)
    expect(again.state().opened?.workflowId).toBe("id2")
    expect(again.state().items.map(({ workflowId }) => workflowId)).toEqual(["id2"])
  })

  it("[WORKFLOW-019|test|changed-while-opening] keeps what was pressed while the first still opened", async () => {
    await lab.desk.create("Other")
    const again = lab.again()
    const release = lab.holdGet("id1")
    void again.load()
    await settle()
    const pressed = again.open("id2")
    release()
    await pressed
    await lab.pass(8_000)
    expect(again.state().opened?.workflowId).toBe("id2")
    expect(again.state().refused).toBeUndefined()
  })

  it("[WORKFLOW-021|test|follows-a-run] opens a run of another window after its own was refused", async () => {
    lab.desk.edit(withAgent(form()))
    await lab.desk.save()
    const { workflowId } = lab.desk.state().opened ?? { workflowId: "" }
    const theirs = { runId: "theirs", workflowId, revision: 2, tries: 1, startedAtMs: 1 }
    const release = lab.hold()
    lab.desk.edit(withStep(form(), "agent1", { text: "x" }))
    const started = lab.desk.start("")
    lab.setRun({ ...theirs, standing: "running", steps: [] })
    await lab.pass(0)
    lab.refuseNext("not_allowed")
    release()
    expect(await started).toBe(false)
    await settle()
    expect(lab.desk.state().watched?.run.runId).toBe("theirs")
  })

  it("[WORKFLOW-021|test|follows-a-run] follows what it shows and nothing else", async () => {
    expect(lab.follows()).toEqual(["list", "runs of id1"])
    lab.desk.edit(withAgent(form()))
    await lab.desk.start("")
    const run = `run ${lab.run()?.runId}`
    expect(lab.follows()).toEqual(["list", run, "runs of id1"])
    await lab.desk.load()
    expect(lab.follows()).toEqual(["list", run, "runs of id1"])
    const other = await lab.desk.create("Other")
    expect(lab.follows()).toEqual(["list", `runs of ${other}`])
    await lab.desk.open("id1")
    expect(lab.follows()).toEqual(["list", run, "runs of id1"])
    await lab.desk.remove()
    await lab.desk.remove()
    expect(lab.follows()).toEqual(["list"])
  })

  it("[WORKFLOW-026|test|ends] says that the agent is done though its words could not be read at first", async () => {
    await lab.desk.ask("Ask me first")
    lab.says({ status: "completed", text: "Done." })
    lab.loseNext("chats")
    await lab.pass(0)
    expect(lab.desk.state().writing).toMatchObject({ standing: "done" })
    await lab.pass(1_000)
    expect(lab.desk.state().writing).toMatchObject({ standing: "done", said: "Done." })
    expect(lab.follows()).not.toContain("chat")
  })

  it("[WORKFLOW-019|test|delete] lets go of one when only the answer was lost", async () => {
    lab.loseNext("delete")
    await lab.desk.remove()
    await settle()
    await lab.pass(0)
    expect(lab.desk.state().opened).toBeUndefined()
  })

  it("[WORKFLOW-021|test|follows-a-run] finds a run that was started elsewhere", async () => {
    await lab.desk.load()
    lab.desk.edit(withAgent(form()))
    lab.loseNext("start")
    await lab.desk.start("")
    await lab.pass(5_000)
    expect(lab.desk.state().watched?.run.runId).toBe(lab.run()?.runId)
  })

  it("[WORKFLOW-021|test|answers] stops telling about a refused answer after a while", async () => {
    lab.desk.edit(withAgent(form()))
    await lab.desk.start("")
    lab.refuseNext("workflow_answered")
    await lab.desk.answer("ask1", false)
    await lab.pass(5_000)
    expect(lab.desk.state().refused).toBeUndefined()
  })

  it("[WORKFLOW-019|test|deleted-elsewhere] closes what another window deleted, and goes on saving", async () => {
    await lab.desk.create("Other")
    lab.kept.delete("id2")
    lab.desk.edit(withAgent(form()))
    expect(await lab.desk.save()).toBe(false)
    expect(lab.desk.state()).toMatchObject({
      refused: { code: "workflow_not_found" },
      opened: { workflowId: "id1" },
    })
    lab.desk.edit(withAgent(form()))
    expect(await lab.desk.save()).toBe(true)
  })

  it("[WORKFLOW-019|test|deleted-elsewhere] closes it without an edit too, and opens what appears", async () => {
    await lab.desk.load()
    const kept = lab.kept.get("id1")
    lab.kept.clear()
    await lab.pass(5_000)
    expect(lab.desk.state().opened).toBeUndefined()
    if (kept) lab.kept.set("id1", kept)
    await lab.pass(5_000)
    expect(lab.desk.state().opened?.workflowId).toBe("id1")
  })

  it("[WORKFLOW-019|test|a-save-fails] stays with a change that can't be saved", async () => {
    await lab.desk.create("Other")
    const mine = withAgent(form())
    lab.desk.edit(mine)
    lab.refuseNext("workflow_invalid")
    await lab.desk.open("id1")
    expect(lab.desk.state()).toMatchObject({
      refused: { code: "workflow_invalid" },
      opened: { workflowId: "id2", saved: false },
    })
    expect(form()).toBe(mine)
    await lab.desk.open("id1")
    expect(lab.kept.get("id2")?.form).toBe(mine)
    expect(lab.desk.state().opened?.workflowId).toBe("id1")
  })

  it("[WORKFLOW-019|test|changed-while-opening] keeps what is changed while another one opens", async () => {
    await lab.desk.create("Other")
    const release = lab.holdGet("id1")
    const opened = lab.desk.open("id1")
    await settle()
    const mine = withAgent(form())
    lab.desk.edit(mine)
    release()
    await opened
    expect(lab.kept.get("id2")?.form).toBe(mine)
    expect(lab.desk.state().opened?.workflowId).toBe("id1")
  })

  it("[WORKFLOW-019|test|the-last-press-wins] shows the workflow that was pressed last", async () => {
    await lab.desk.create("Other")
    const release = lab.holdGet("id1")
    const slow = lab.desk.open("id1")
    await settle()
    await lab.desk.open("id2")
    release()
    await slow
    expect(lab.desk.state().opened?.workflowId).toBe("id2")
  })

  it("[WORKFLOW-021|test|one-press-one-run] starts one run however often Run is pressed", async () => {
    lab.desk.edit(withAgent(form()))
    const both = await Promise.all([lab.desk.start(""), lab.desk.start("")])
    expect(both).toEqual([true, false])
    expect(lab.calls.filter((call) => call.startsWith("start"))).toHaveLength(1)
    expect(lab.desk.state().starting).toBe(false)
  })

  it("[WORKFLOW-021|test|follows-a-run] goes on following after a look that failed", async () => {
    lab.desk.edit(withAgent(form()))
    lab.failLook()
    await lab.desk.start("")
    expect(lab.desk.state()).toMatchObject({
      watched: undefined,
      refused: { code: "unavailable" },
    })
    await lab.pass(1_000)
    expect(lab.desk.state().watched?.run.standing).toBe("running")
    expect(lab.desk.state().refused).toBeUndefined()
  })

  it("[WORKFLOW-021|test|the-last-press-wins] leaves the run that is watched now alone", async () => {
    lab.desk.edit(withAgent(form()))
    await lab.desk.start("")
    const mine = lab.desk.state().opened?.workflowId ?? ""
    const release = lab.hold()
    lab.desk.edit(withStep(form(), "agent1", { text: "x" }))
    const saved = lab.desk.save()
    release()
    await saved
    const stopped = lab.desk.stop()
    await lab.desk.create("Other")
    await stopped
    expect(lab.desk.state().opened?.workflowId).not.toBe(mine)
    expect(lab.desk.state().watched).toBeUndefined()
  })

  it("[WORKFLOW-026|test|asked-and-shown] sends the words with the workflow, and shows what the agent saved", async () => {
    expect(await lab.desk.ask("  Ask me about refunds over $50 ")).toBe(true)
    const [{ sessionId, text } = { sessionId: "", text: "" }] = lab.sent
    expect(lab.calls).toContain("chat in own")
    expect(text).toMatch(/^Ask me about refunds over \$50\n\n/)
    expect(text).toContain("workflowId id1")
    expect(lab.desk.state()).toMatchObject({
      mode: "build",
      writing: { standing: "writing", sessionId },
    })
    const kept = lab.kept.get("id1")
    if (!kept) throw new Error("not saved")
    const written = withAgent(kept.form)
    lab.kept.set("id1", { ...kept, form: written, revision: kept.revision + 1 })
    await lab.pass(1_000)
    expect(lab.desk.state().opened?.form).toEqual(written)
    expect(lab.desk.state().writing?.standing).toBe("writing")
  })

  it("[WORKFLOW-026|test|saved-first] saves what is open before it asks", async () => {
    lab.desk.edit(withAgent(form()))
    const before = lab.saves.length
    const release = lab.hold()
    const asked = lab.desk.ask("Go on")
    await settle()
    expect(lab.sent).toEqual([])
    release()
    expect(await asked).toBe(true)
    expect(lab.saves.length).toBeGreaterThan(before)
    lab.desk.edit(emptyForm("Again"))
    lab.refuseNext("unavailable")
    expect(await lab.desk.ask("Once more")).toBe(false)
    expect(lab.sent).toHaveLength(1)
  })

  it("[WORKFLOW-026|test|one-at-a-time] asks one agent for one workflow", async () => {
    const both = await Promise.all([lab.desk.ask("One"), lab.desk.ask("Two")])
    expect(both).toEqual([true, false])
    expect(await lab.desk.ask("Three")).toBe(false)
    expect(lab.sent).toHaveLength(1)
    await lab.desk.create("Other")
    expect(lab.desk.state().writing).toBeUndefined()
    expect(await lab.desk.ask("Four")).toBe(true)
    expect(lab.sent).toHaveLength(2)
  })

  it("[WORKFLOW-026|test|found-again] finds the agent that writes from another window", async () => {
    await lab.desk.ask("One")
    const other = lab.again()
    await other.load()
    await settle()
    expect(other.state().writing).toMatchObject({
      standing: "writing",
      sessionId: lab.sent[0]?.sessionId,
    })
    expect(await other.ask("Two")).toBe(false)
    expect(lab.sent).toHaveLength(1)
    lab.says({ status: "completed", text: "Done." })
    const later = lab.again()
    await later.load()
    await settle()
    expect(later.state().writing).toEqual({
      standing: "earlier",
      sessionId: lab.sent[0]?.sessionId,
    })
  })

  it("[WORKFLOW-026|test|asked-and-shown] asks for the workflow that was open when it was pressed", async () => {
    const release = lab.hold()
    lab.desk.edit(withAgent(form()))
    const asked = lab.desk.ask("For this one")
    const other = lab.desk.create("Other")
    release()
    await other
    const isSent = await asked
    expect(lab.sent.every(({ text }) => text.includes("workflowId id1"))).toBe(true)
    expect(lab.sent).toHaveLength(isSent ? 1 : 0)
  })

  it.each([
    ["é", 3_900, true],
    ["é", 4_100, false],
  ])(
    "[WORKFLOW-026|test|refused-keeps-the-words] counts bytes: %s x %i",
    async (letter, times, fits) => {
      expect(await lab.desk.ask(letter.repeat(times))).toBe(fits)
      expect(lab.desk.state().refused?.code).toBe(fits ? undefined : "message_too_long")
    },
  )

  it("[WORKFLOW-026|test|ends] waits for its own turn, not the one before", async () => {
    lab.says({ status: "completed", text: "Before" })
    lab.showsIt(false)
    await lab.desk.ask("Go on")
    await lab.pass(1_000)
    expect(lab.desk.state().writing?.standing).toBe("writing")
    lab.showsIt(true)
    await lab.pass(1_000)
    expect(lab.desk.state().writing?.standing).toBe("done")
  })

  it("[WORKFLOW-026|test|refused-keeps-the-words] says why, and sends the same message again", async () => {
    lab.loseNext("send")
    expect(await lab.desk.ask("Go on")).toBe(false)
    expect(lab.desk.state()).toMatchObject({ refused: { code: "unavailable" } })
    expect(lab.desk.state().writing).toBeUndefined()
    lab.says({ status: "completed" })
    expect(await lab.desk.ask("Go on")).toBe(true)
    expect(lab.sent[1]).toEqual(lab.sent[0])
  })

  it("[WORKFLOW-026|test|refused-keeps-the-words] keeps them when somebody else's message is what runs", async () => {
    lab.loseNext("send")
    expect(await lab.desk.ask("Go on")).toBe(false)
    lab.showsIt(false)
    expect(await lab.desk.ask("Go on")).toBe(false)
    expect(lab.sent).toHaveLength(1)
  })

  it("[WORKFLOW-026|test|refused-keeps-the-words] finds that a message it was unsure of arrived", async () => {
    lab.loseNext("send")
    expect(await lab.desk.ask("Go on")).toBe(false)
    expect(await lab.desk.ask("Go on")).toBe(true)
    expect(lab.sent).toHaveLength(1)
    expect(lab.desk.state().writing?.standing).toBe("writing")
  })

  it.each([
    [{ status: "completed", text: "Done. Press Run." }, "done", "Done. Press Run."],
    [{ status: "failed", text: "x" }, "stopped", undefined],
  ])(
    "[WORKFLOW-026|test|ends] stops looking when the turn ended: %j",
    async (now, standing, said) => {
      await lab.desk.ask("Go on")
      lab.says({ status: "running", asks: true })
      await lab.pass(1_000)
      expect(lab.desk.state().writing?.standing).toBe("waiting")
      lab.says(now)
      await lab.pass(1_000)
      expect(lab.desk.state().writing).toMatchObject({ standing })
      expect(lab.desk.state().writing?.said).toBe(said)
      const looks = lab.calls.filter((call) => call === "look at the chat").length
      await lab.pass(1_000)
      expect(lab.calls.filter((call) => call === "look at the chat")).toHaveLength(looks)
      expect(await lab.desk.ask("And more")).toBe(true)
      expect(lab.sent[1]?.sessionId).toBe(lab.sent[0]?.sessionId)
      expect(lab.sent[1]?.turnId).not.toBe(lab.sent[0]?.turnId)
    },
  )

  it("[WORKFLOW-026|test|ends] says so when the chat was deleted, and asks in a new one", async () => {
    await lab.desk.ask("Go on")
    lab.deleteChats()
    await lab.pass(1_000)
    expect(lab.desk.state().writing).toEqual({ standing: "stopped" })
    await lab.desk.ask("Go on")
    expect(lab.sent[1]?.sessionId).not.toBe(lab.sent[0]?.sessionId)
  })
})
