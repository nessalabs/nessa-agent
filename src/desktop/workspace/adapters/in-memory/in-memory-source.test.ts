import { describe, expect, it } from "vitest"
import type { WorkspaceUpdate } from "../../application/ports"
import { WorkspaceSourceError } from "../../application/ports"
import {
  atWork,
  messageText,
  type QuestionChoice,
  type Transcript,
  type TranscriptAsked,
} from "../../model/transcript"
import { inMemoryChannels } from "./in-memory-channels"
import { inMemorySource, type Schedule } from "./in-memory-source"
import { sampleWorkspace } from "./sample-workspace"
import { scriptTiming } from "./scripted-replies"
import { fixtureCatalog } from "./fixture-catalog"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"

function manualSchedule() {
  let now = 1_000_000
  let timers: { at: number; run: () => void; cancelled: boolean }[] = []
  const schedule: Schedule = {
    now: () => now,
    after(ms, run) {
      const timer = { at: now + ms, run, cancelled: false }
      timers.push(timer)
      return () => {
        timer.cancelled = true
      }
    },
  }
  const advance = (ms: number) => {
    const until = now + ms
    for (;;) {
      const due = timers
        .filter((timer) => !timer.cancelled && timer.at <= until)
        .sort((a, b) => a.at - b.at)[0]
      if (!due) break
      now = due.at
      due.cancelled = true
      due.run()
    }
    now = until
    timers = timers.filter((timer) => !timer.cancelled)
  }
  return { schedule, advance, pending: () => timers.filter((t) => !t.cancelled).length }
}

function sourceWithQuestions(questions: NonNullable<Transcript["questions"]>) {
  const clock = manualSchedule()
  const seed = sampleWorkspace(clock.schedule.now())
  const held = seed.transcripts.get("split-panes")
  if (!held) throw new Error("split-panes has no transcript")
  seed.transcripts.set("split-panes", { ...held, questions })
  return inMemorySource(clock.schedule, seed)
}

const place = (change: Partial<TranscriptAsked> = {}): TranscriptAsked => ({
  key: "where",
  prompt: "Pick a place",
  multiSelect: false,
  freeText: false,
  required: true,
  options: [
    { value: "here", label: "Here" },
    { value: "there", label: "There" },
  ],
  ...change,
})

const flush = async () => {
  for (let i = 0; i < 5; i++) await Promise.resolve()
}

function started() {
  const clock = manualSchedule()
  const source = inMemorySource(clock.schedule)
  const updates: WorkspaceUpdate[] = []
  source.subscribe((update) => updates.push(update))
  const listed = updates.splice(0)
  return { ...clock, source, updates, listed }
}

describe("the in-memory source", () => {
  it("tells each new listener the models it lists before anything else", () => {
    const { listed } = started()
    expect(listed).toEqual([
      { kind: "catalog", gatewayId: LOCAL_GATEWAY_ID, catalog: fixtureCatalog },
    ])
  })

  it("offers the sample index and every session's conversation", async () => {
    const { source } = started()
    const index = await source.index()
    expect(index.sections.length).toBeGreaterThan(0)
    expect(index.sessions.length).toBeGreaterThan(10)
    const transcript = await source.transcript(index.sessions[0].id)
    expect(transcript.messages.length).toBeGreaterThan(0)
  })

  it("keeps a changed switch in its index", async () => {
    const { source } = started()
    const channels = inMemoryChannels({
      add: (channel) => source.addChannel(channel),
      change: (channelId, next) => source.changeChannel(channelId, next),
    })
    const changed = await channels.setOwnBranches?.("desktop-app", false, "off")
    expect(changed?.ownBranches).toBe(false)
    const { channels: listed } = await source.index()
    expect(listed.find(({ id }) => id === "desktop-app")).toEqual(changed)
  })

  it("refuses a session it does not have, by type", async () => {
    const { source } = started()
    await expect(source.transcript("missing")).rejects.toMatchObject({
      reason: "unknown-session",
    })
    await expect(
      source.send({
        initiator: "person",
        sessionId: "missing",
        messageId: "m",
        text: "hi",
        model: { provider: "anthropic", modelId: "claude-opus-5" },
      }),
    ).rejects.toBeInstanceOf(WorkspaceSourceError)
  })

  it("refuses a different owner ask without settling the waiting one", async () => {
    const { source } = started()
    const sessionId = "rate-limit"
    const [waiting] = source.ownerDecisions(sessionId)
    expect(waiting.outcome.state).toBe("waiting")
    const request = {
      sessionId,
      initiator: "person" as const,
      messageId: "answer",
      text: "In the gateway",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
    }
    await expect(
      source.send({ ...request, expectedAskId: "previous" }),
    ).rejects.toMatchObject({ reason: "not-waiting" })
    expect(source.ownerDecisions(sessionId)).toEqual([waiting])
    await source.send({ ...request, expectedAskId: waiting.ask.askId })
    expect(source.ownerDecisions(sessionId)[0].outcome.state).toBe("decided")
  })

  it("thinks, reads around, then streams a reply a few words at a time and rests", async () => {
    const { source, updates, advance } = started()
    await source.send({
      initiator: "person",
      sessionId: "new",
      messageId: "m1",
      text: "Sketch a calmer header",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
      start: { channelId: "desktop-app", title: "Sketch a calmer header" },
    })
    const latest = () =>
      updates.filter((update) => update.kind === "transcript").at(-1) as Extract<
        WorkspaceUpdate,
        { kind: "transcript" }
      >
    expect(updates[0]).toMatchObject({
      kind: "session",
      session: { id: "new", status: "running" },
    })
    expect(latest().transcript.activity?.label).toBe("Thinking")
    advance(scriptTiming.readingMs)
    expect(latest().transcript.activity?.label).toBe("Reading the workspace")
    advance(scriptTiming.answerMs - scriptTiming.readingMs + scriptTiming.stepMs)
    const first = latest().transcript
    expect(first.activity).toBeNull()
    expect(messageText(first.messages.at(-1)!).split(/\s+/).filter(Boolean)).toHaveLength(
      scriptTiming.wordsPerStep,
    )
    advance(10_000)
    const done = latest().transcript
    expect(messageText(done.messages.at(-1)!)).toMatch(/^On it\./)
    const summaries = updates.filter((update) => update.kind === "session")
    expect(summaries.at(-1)).toMatchObject({ session: { status: "idle" } })
  })

  it("stops a reply where it got to, rests the session, records the stop, and refuses a second", async () => {
    const { source, updates, advance, pending } = started()
    await source.send({
      initiator: "person",
      sessionId: "new",
      messageId: "m1",
      text: "Sketch a calmer header",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
      start: { channelId: "desktop-app", title: "Sketch a calmer header" },
    })
    advance(scriptTiming.answerMs + scriptTiming.stepMs)
    const transcripts = () =>
      updates.flatMap((update) =>
        update.kind === "transcript" ? [update.transcript] : [],
      )
    expect(atWork(transcripts().at(-1))).toBe(true)
    await source.stop("new", "person")
    expect(atWork(transcripts().at(-1))).toBe(false)
    expect(pending()).toBe(0)
    const summaries = updates.filter((update) => update.kind === "session")
    expect(summaries.at(-1)).toMatchObject({ session: { status: "idle" } })
    expect(source.audit().at(-1)).toMatchObject({
      sessionId: "new",
      action: "stop",
      initiator: "person",
      before: { turn: "m1" },
      outcome: "taken",
    })
    await expect(source.stop("new", "person")).rejects.toMatchObject({
      reason: "not-waiting",
    })
    expect(source.audit().at(-1)).toMatchObject({
      action: "stop",
      before: { turn: null },
      outcome: { refused: "not-waiting" },
    })
  })

  it("records the access a change moved from and the one it asked for", async () => {
    const { source } = started()
    await source.send({
      initiator: "person",
      sessionId: "new",
      messageId: "m1",
      text: "Sketch a calmer header",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
      start: { channelId: "desktop-app", title: "Sketch a calmer header" },
    })
    await source.stop("new", "person")
    await source.setAccess("new", "auto", "person")
    await source.setAccess("new", "full", "agent")
    const changes = source.audit().filter((entry) => entry.action === "set-access")
    expect(changes).toMatchObject([
      { access: "auto", initiator: "person", before: { access: null }, outcome: "taken" },
      {
        access: "full",
        initiator: "agent",
        before: { access: "auto" },
        outcome: "taken",
      },
    ])
  })

  it("previews what a running session is at, step by step, without moving it in the lists", async () => {
    const { source, updates, advance } = started()
    await source.send({
      initiator: "person",
      sessionId: "new",
      messageId: "m1",
      text: "Sketch a calmer header",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
      start: { channelId: "desktop-app", title: "Sketch a calmer header" },
    })
    const summary = () =>
      (
        updates.filter((update) => update.kind === "session").at(-1) as Extract<
          WorkspaceUpdate,
          { kind: "session" }
        >
      ).session
    const began = summary()
    expect(began.preview).toBe("Sketch a calmer header")
    advance(scriptTiming.readingMs)
    expect(summary().preview).toBe("Reading the workspace")
    expect(summary().updatedAt).toBe(began.updatedAt)
    advance(scriptTiming.answerMs - scriptTiming.readingMs)
    expect(summary().preview).not.toBe("Reading the workspace")
    advance(10_000)
    expect(summary()).toMatchObject({
      status: "idle",
      preview: expect.stringMatching(/^On it\./),
    })
  })

  it("says what is going on at each beat in the session's summary, at its revision, and nothing once at rest", async () => {
    const { source, updates, advance } = started()
    await source.send({
      initiator: "person",
      sessionId: "new",
      messageId: "m1",
      text: "Sketch a calmer header",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
      start: { channelId: "desktop-app", title: "Sketch a calmer header" },
    })
    const summaries = () =>
      updates.flatMap((update) => (update.kind === "session" ? [update.session] : []))
    expect(summaries().at(-1)?.now).toBe("Thinking about “sketch a calmer header”")
    advance(scriptTiming.readingMs)
    expect(summaries().at(-1)?.now).toBe(
      "Reading what #desktop-app already has around “sketch a calmer header”",
    )
    advance(scriptTiming.answerMs - scriptTiming.readingMs)
    expect(summaries().at(-1)?.now).toBe(
      "Writing a short plan for “sketch a calmer header”",
    )
    advance(10_000)
    expect(summaries().at(-1)).toMatchObject({ status: "idle", now: undefined })
    const revisions = summaries().map((summary) => summary.revision)
    expect(revisions).toEqual(revisions.map((_, index) => index + 1))
  })

  it("refuses an answer the review does not offer, and records the refusal (#444)", async () => {
    const clock = manualSchedule()
    const seed = sampleWorkspace(clock.schedule.now())
    const held = seed.transcripts.get("notarize")
    if (!held?.approvals[0]) throw new Error("notarize asks for nothing")
    seed.transcripts.set("notarize", {
      ...held,
      approvals: [
        {
          ...held.approvals[0],
          options: held.approvals[0].options.filter(
            (option) => option.choice !== "always",
          ),
        },
      ],
    })
    const source = inMemorySource(clock.schedule, seed)
    await expect(
      source.approve("notarize", held.approvals[0].id, "always", "person", "always"),
    ).rejects.toMatchObject({ reason: "not-supported" })
    expect(source.audit().at(-1)).toMatchObject({
      action: "allow-always",
      outcome: { refused: "not-supported" },
    })
    await source.approve("notarize", held.approvals[0].id, "once", "person", "once")
    expect((await source.transcript("notarize")).approvals).toEqual([])
  })

  it("says a waiting session waits, runs what was allowed, and says nothing once denied", async () => {
    const { source, advance } = started()
    const index = await source.index()
    const now = (id: string) => index.sessions.find((session) => session.id === id)?.now
    expect(now("retry-budget")).toMatch(/^Waiting to run the reconnect tests/)
    expect(index.sessions.filter((s) => s.status === "idle").map((s) => s.now)).toEqual(
      index.sessions.filter((s) => s.status === "idle").map(() => undefined),
    )
    const asked = await source.transcript("retry-budget")
    await source.approve("retry-budget", asked.approvals[0]!.id, "once", "person", "once")
    const running = (await source.index()).sessions.find((s) => s.id === "retry-budget")
    expect(running?.now).toBe("Running cargo test, as you allowed")
    advance(scriptTiming.commandMs)
    const rested = (await source.index()).sessions.find((s) => s.id === "retry-budget")
    expect(rested?.now).toBeUndefined()
    const waiting = await source.transcript("notarize")
    await source.deny("notarize", waiting.approvals[0]!.id, "person", "deny")
    const denied = (await source.index()).sessions.find((s) => s.id === "notarize")
    expect(denied?.now).toBeUndefined()
  })

  it("keeps earlier messages as the same values while a reply streams", async () => {
    const { source, updates, advance } = started()
    await source.send({
      initiator: "person",
      sessionId: "split-panes",
      messageId: "m1",
      text: "More",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
    })
    advance(scriptTiming.answerMs + scriptTiming.stepMs * 3)
    const transcripts = updates
      .filter((update) => update.kind === "transcript")
      .map(
        (update) =>
          (update as Extract<WorkspaceUpdate, { kind: "transcript" }>).transcript,
      )
    const [a, b] = transcripts.slice(-2)
    expect(a.messages[0]).toBe(b.messages[0])
  })

  it("runs an approved command, or lets it go when denied", async () => {
    const { source, updates, advance } = started()
    const before = await source.transcript("retry-budget")
    await source.approve(
      "retry-budget",
      before.approvals[0]!.id,
      "once",
      "person",
      "once",
    )
    expect(updates.at(-1)).toMatchObject({
      kind: "transcript",
      transcript: { approvals: [] },
    })
    advance(scriptTiming.commandMs)
    const after = await source.transcript("retry-budget")
    expect(after.messages.at(-1)?.parts[0]).toMatchObject({ kind: "step", label: "Ran" })
    const waiting = await source.transcript("notarize")
    await source.deny("notarize", waiting.approvals[0]!.id, "agent", "deny")
    expect(messageText((await source.transcript("notarize")).messages.at(-1)!)).toMatch(
      /won’t run it/,
    )
    expect(source.audit()[0].before?.waitingOn).toEqual({
      approvalId: before.approvals[0]!.id,
      command: before.approvals[0]!.command,
    })
    const [allowed, denied] = source.audit()
    expect(allowed.after).toBe(allowed.before!.revision + 1)
    expect(denied.after).toBeGreaterThan(denied.before!.revision)
    expect(Object.isFrozen(allowed.before)).toBe(true)
    expect(Object.isFrozen(allowed.before?.waitingOn)).toBe(true)
    expect(
      source.audit().map((d) => [d.sessionId, d.action, d.initiator, d.outcome]),
    ).toEqual([
      ["retry-budget", "allow-once", "person", "taken"],
      ["notarize", "deny", "agent", "taken"],
    ])
  })

  it("records the held ask and the choices, including own words, and a refusal when it is not waiting", async () => {
    const clock = manualSchedule()
    const seed = sampleWorkspace(clock.schedule.now())
    const held = seed.transcripts.get("split-panes")
    if (!held) throw new Error("split-panes has no transcript")
    seed.transcripts.set("split-panes", {
      ...held,
      questions: [
        {
          executionId: "e1",
          questionId: "q1",
          message: "Where should this land?",
          questions: [
            {
              key: "where",
              prompt: "Pick a place",
              multiSelect: false,
              freeText: true,
              required: false,
              options: [{ value: "here", label: "Here" }],
            },
          ],
        },
        {
          executionId: "e1",
          questionId: "q2",
          message: "Keep the old name?",
          questions: [
            {
              key: "keep",
              prompt: "Keep it",
              multiSelect: false,
              freeText: false,
              required: false,
              options: [{ value: "yes", label: "Yes" }],
            },
          ],
        },
      ],
    })
    const source = inMemorySource(clock.schedule, seed)
    const summaryBefore = seed.index.sessions.find(
      (session) => session.id === "split-panes",
    )
    if (!summaryBefore) throw new Error("split-panes has no summary")
    await source.answerQuestion(
      "split-panes",
      "e1",
      "q1",
      [{ key: "where", values: ["here"], ownWords: "secret words" }],
      "person",
    )
    const answered = await source.transcript("split-panes")
    expect(answered.questions?.map((question) => question.questionId)).toEqual(["q2"])
    const taken = source.audit().at(-1)
    expect(taken).toMatchObject({
      action: "answer-question",
      executionId: "e1",
      questionId: "q1",
      initiator: "person",
      outcome: "taken",
    })
    expect(taken?.after).toBe(answered.revision)
    expect(taken?.after).toBe(held.revision + 1)
    expect(taken?.before?.revision).toBe(summaryBefore.revision)
    expect(taken?.after).not.toBe(taken?.before?.revision)
    expect(taken?.question).toMatchObject({
      questionId: "q1",
      message: "Where should this land?",
      questions: [{ key: "where", options: [{ value: "here", label: "Here" }] }],
    })
    expect(taken?.choices).toEqual([
      { key: "where", values: ["here"], ownWords: "secret words" },
    ])
    expect(JSON.stringify(taken?.question)).not.toContain("secret words")
    expect(JSON.stringify(answered.messages)).not.toContain("secret words")
    expect(JSON.stringify(summaryBefore)).not.toContain("secret words")
    await source.answerQuestion("split-panes", "e1", "q2", null, "agent")
    const declined = await source.transcript("split-panes")
    expect(declined.questions).toEqual([])
    const declinedAudit = source.audit().at(-1)
    expect(declinedAudit).toMatchObject({
      action: "decline-question",
      executionId: "e1",
      questionId: "q2",
      initiator: "agent",
      outcome: "taken",
    })
    expect(declinedAudit?.after).toBe(declined.revision)
    expect(declinedAudit?.after).toBe(answered.revision + 1)
    expect(declinedAudit?.before?.revision).toBe(summaryBefore.revision + 1)
    expect(declinedAudit?.question).toMatchObject({ questionId: "q2" })
    expect(declinedAudit).not.toHaveProperty("choices")
    await expect(
      source.answerQuestion("split-panes", "e1", "q1", null, "person"),
    ).rejects.toMatchObject({ reason: "not-waiting" })
    expect(source.audit().at(-1)).toMatchObject({
      action: "decline-question",
      questionId: "q1",
      outcome: { refused: "not-waiting" },
    })
  })

  it("refuses a question answer the ask does not offer, before removing it", async () => {
    const ask = [
      {
        executionId: "e1",
        questionId: "q1",
        message: "Where should this land?",
        questions: [place()],
      },
    ]
    const refused = async (choices: QuestionChoice[]) => {
      const source = sourceWithQuestions(ask)
      const before = await source.transcript("split-panes")
      await expect(
        source.answerQuestion("split-panes", "e1", "q1", choices, "person"),
      ).rejects.toMatchObject({ reason: "not-supported" })
      const still = await source.transcript("split-panes")
      expect(still.revision).toBe(before.revision)
      expect(still.questions).toEqual(before.questions)
      expect(source.audit().at(-1)).toMatchObject({
        action: "answer-question",
        questionId: "q1",
        outcome: { refused: "not-supported" },
        question: { questionId: "q1", message: "Where should this land?" },
        choices,
      })
      expect(source.audit().at(-1)).not.toHaveProperty("after")
    }
    await refused([{ key: "where", values: ["elsewhere"] }])
    await refused([{ key: "where", values: ["here", "there"] }])
    await refused([{ key: "where", values: ["here"], ownWords: "mine" }])
    await refused([{ key: "other", values: ["here"] }])
    await refused([{ key: "where", values: ["here", "here"] }])
    await refused([])
    const wordsOnly = sourceWithQuestions([
      {
        executionId: "e1",
        questionId: "q1",
        message: "Where should this land?",
        questions: [place({ freeText: true })],
      },
    ])
    const beforeWords = await wordsOnly.transcript("split-panes")
    await expect(
      wordsOnly.answerQuestion(
        "split-panes",
        "e1",
        "q1",
        [{ key: "where", values: [], ownWords: "mine" }],
        "person",
      ),
    ).rejects.toMatchObject({ reason: "not-supported" })
    expect((await wordsOnly.transcript("split-panes")).revision).toBe(
      beforeWords.revision,
    )
    const taken = sourceWithQuestions(ask)
    await taken.answerQuestion(
      "split-panes",
      "e1",
      "q1",
      [{ key: "where", values: ["there"] }],
      "person",
    )
    expect((await taken.transcript("split-panes")).questions).toEqual([])
    expect(taken.audit().at(-1)?.choices).toEqual([{ key: "where", values: ["there"] }])
  })

  it("keeps two question selections apart in the audit", async () => {
    const ask = [
      {
        executionId: "e1",
        questionId: "q1",
        message: "Where should this land?",
        questions: [place({ freeText: true, required: false })],
      },
    ]
    const select = async (choices: QuestionChoice[]) => {
      const source = sourceWithQuestions(ask)
      await source.answerQuestion("split-panes", "e1", "q1", choices, "person")
      const transcript = await source.transcript("split-panes")
      return { audit: source.audit().at(-1), transcript }
    }
    const here = await select([
      { key: "where", values: ["here"], ownWords: "secret words" },
    ])
    const there = await select([{ key: "where", values: ["there"] }])
    expect(here.audit?.choices).toEqual([
      { key: "where", values: ["here"], ownWords: "secret words" },
    ])
    expect(there.audit?.choices).toEqual([{ key: "where", values: ["there"] }])
    expect(here.audit?.choices).not.toEqual(there.audit?.choices)
    expect(here.audit?.question).toEqual(there.audit?.question)
    expect(JSON.stringify(here.transcript.messages)).not.toContain("secret words")
    expect(JSON.stringify(there.transcript.messages)).not.toContain("secret words")
  })

  it("refuses an answer to an approval that is not waiting, and records it all the same", async () => {
    const { source } = started()
    await expect(
      source.approve("split-panes", "nothing", "once", "person", "once"),
    ).rejects.toMatchObject({
      reason: "not-waiting",
    })
    expect(source.audit()).toMatchObject([
      {
        sessionId: "split-panes",
        approvalId: "nothing",
        action: "allow-once",
        initiator: "person",
        outcome: { refused: "not-waiting" },
      },
    ])
  })

  it("stops an old answer when the session is sent to again", async () => {
    const { source, advance, updates } = started()
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    await source.send({
      initiator: "person",
      sessionId: "frost",
      messageId: "m1",
      text: "one",
      model,
    })
    advance(scriptTiming.answerMs - 1)
    await source.send({
      initiator: "person",
      sessionId: "frost",
      messageId: "m2",
      text: "two",
      model,
    })
    advance(20_000)
    const replies = (await source.transcript("frost")).messages.filter(
      (message) => message.role === "agent" && messageText(message).includes("“one”"),
    )
    expect(replies).toHaveLength(0)
    expect(updates.length).toBeGreaterThan(0)
  })

  it("ends a reply cut off by the next message, so it is no longer being written", async () => {
    const { source, advance } = started()
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    const writing = async () =>
      (await source.transcript("frost")).messages.filter(
        (message) => "working" in message && message.working,
      )
    await source.send({
      initiator: "person",
      sessionId: "frost",
      messageId: "m1",
      text: "one",
      model,
    })
    advance(scriptTiming.answerMs + scriptTiming.stepMs)
    expect(await writing()).toHaveLength(1)
    await source.send({
      initiator: "person",
      sessionId: "frost",
      messageId: "m2",
      text: "two",
      model,
    })
    expect(await writing()).toHaveLength(0)
    advance(20_000)
    expect(await writing()).toHaveLength(0)
  })

  it("takes a message sent again under the same id once", async () => {
    const { source, pending, updates } = started()
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    await source.send({
      initiator: "person",
      sessionId: "frost",
      messageId: "m1",
      text: "one",
      model,
    })
    const timers = pending()
    const heard = updates.length
    await source.send({
      initiator: "person",
      sessionId: "frost",
      messageId: "m1",
      text: "one",
      model,
    })
    expect(pending()).toBe(timers)
    expect(updates).toHaveLength(heard)
    const held = (await source.transcript("frost")).messages.filter((m) => m.id === "m1")
    expect(held).toHaveLength(1)
  })

  it("never gives two contents one revision: a new session's first change follows what a read said", async () => {
    const { source } = started()
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    let early: Promise<Transcript> | undefined
    source.subscribe((update) => {
      if (update.kind === "session" && update.session.id === "fresh" && !early)
        early = source.transcript("fresh")
    })
    await source.send({
      initiator: "person",
      sessionId: "fresh",
      messageId: "m1",
      text: "one",
      model,
      start: { channelId: "desktop-app", title: "One" },
    })
    const first = await early
    const after = await source.transcript("fresh")
    const byRevision = new Map<number, Transcript>()
    for (const seen of [first, after]) {
      if (!seen) continue
      const held = byRevision.get(seen.revision)
      if (held) expect(seen).toEqual(held)
      byRevision.set(seen.revision, seen)
    }
    expect(after.messages.map((message) => message.id)).toEqual(["m1"])
  })

  it("records a same-tick message before the approval answer it overtakes", async () => {
    const { source } = started()
    const sent = source.send({
      initiator: "person",
      sessionId: "signing",
      messageId: "m1",
      text: "go on without it",
      model: { provider: "openai", modelId: "gpt-6-astra" },
    })
    const answered = source.approve("signing", "signing-import", "once", "person", "once")
    await expect(answered).rejects.toMatchObject({ reason: "not-waiting" })
    await sent
    expect(source.audit()).toMatchObject([
      {
        action: "let-go",
        messageId: "m1",
        approvalId: "signing-import",
        outcome: "taken",
      },
      {
        action: "allow-once",
        approvalId: "signing-import",
        outcome: { refused: "not-waiting" },
      },
    ])
  })

  it("records an answer taken in the same tick before the message that finds nothing waiting", async () => {
    const { source } = started()
    const answered = source.approve("signing", "signing-import", "once", "person", "once")
    const sent = source.send({
      initiator: "person",
      sessionId: "signing",
      messageId: "m1",
      text: "after the answer",
      model: { provider: "openai", modelId: "gpt-6-astra" },
    })
    await answered
    await sent
    expect(source.audit().map((entry) => entry.action)).toEqual(["allow-once"])
    expect(source.audit()[0]).toMatchObject({ outcome: "taken" })
  })

  it("lets an approval go when the session is sent to instead, so it rests with nothing asked", async () => {
    const { source, advance } = started()
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    const asked = (await source.transcript("retry-budget")).approvals[0]
    expect(asked).toBeDefined()
    const onRecord: (string | undefined)[] = []
    source.subscribe((update) => {
      if (update.kind === "transcript" && update.transcript.sessionId === "retry-budget")
        if (update.transcript.approvals.length === 0)
          onRecord.push(source.audit().find((entry) => entry.messageId === "m1")?.action)
    })
    await source.send({
      initiator: "agent",
      sessionId: "retry-budget",
      messageId: "m1",
      text: "hello",
      model,
    })
    const [letGo] = source.audit()
    expect(letGo).toMatchObject({
      action: "let-go",
      approvalId: asked?.id,
      messageId: "m1",
      initiator: "agent",
      outcome: "taken",
      before: { waitingOn: { approvalId: asked?.id } },
    })
    expect(letGo.after).toBeGreaterThan(letGo.before!.revision)
    expect(onRecord[0]).toBe("let-go")
    advance(60_000)
    expect((await source.transcript("retry-budget")).approvals).toEqual([])
    await expect(
      source.approve("retry-budget", asked?.id ?? "", "once", "person", "once"),
    ).rejects.toThrow(WorkspaceSourceError)
  })

  it("records a call it carried out as taken, whatever a listener does with the update", async () => {
    const { source } = started()
    const error = console.error
    const logged: unknown[][] = []
    console.error = (...args: unknown[]) => void logged.push(args)
    const heard: string[] = []
    source.subscribe(() => {
      throw new Error("a listener's own fault")
    })
    source.subscribe((update) => heard.push(update.kind))
    try {
      await source.setPinned("frost", false, "person")
    } finally {
      console.error = error
    }
    expect(source.audit().at(-1)?.outcome).toBe("taken")
    expect(heard).toContain("session")
    expect(logged).toHaveLength(2)
    for (const [said, thrown] of logged) {
      expect(said).toBe("A workspace listener failed")
      expect(String(thrown)).toMatch(/a listener's own fault/)
    }
  })

  it("begins no session again under an archived id", async () => {
    const { source } = started()
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    await source.archive("frost", "person")
    await expect(
      source.send({
        initiator: "person",
        sessionId: "frost",
        messageId: "m1",
        text: "again",
        model,
        start: { channelId: "desktop-app", title: "Again" },
      }),
    ).rejects.toThrow(WorkspaceSourceError)
  })

  it("forks a session into a new one listed as it is, its turns copied above the line, and records the fork", async () => {
    const { source, updates } = started()
    const before = await source.transcript("frost")
    const said = before.messages.filter(
      (message) => message.role === "user" || message.role === "agent",
    )
    const forked = await source.fork("frost", "person")
    expect(forked).not.toBe("frost")
    const original = (await source.index()).sessions.find((each) => each.id === "frost")
    expect(updates.at(-1)).toMatchObject({
      kind: "session",
      session: { id: forked, title: original?.title, status: "idle", pinned: false },
    })
    const copy = await source.transcript(forked)
    expect(copy.messages.slice(0, -1).map((message) => message.role)).toEqual(
      said.map((message) => message.role),
    )
    expect(copy.messages.at(-1)).toMatchObject({
      role: "handoff",
      handoff: { kind: "fork", omittedTurns: 0 },
    })
    expect((await source.transcript("frost")).messages).toEqual(before.messages)
    expect(source.audit().map((d) => [d.sessionId, d.action, d.outcome])).toEqual([
      ["frost", "fork", "taken"],
    ])
    await expect(source.fork("nobody", "person")).rejects.toMatchObject({
      reason: "unknown-session",
    })
  })

  it("starts one side chat with nothing shown, out of the index, that goes with its chat", async () => {
    const { source, updates } = started()
    const side = await source.startSideChat("frost", "person")
    expect(updates.at(-1)).toMatchObject({
      kind: "session",
      session: { id: side, sideOf: "frost", status: "idle" },
    })
    expect((await source.transcript(side)).messages).toEqual([])
    expect((await source.index()).sessions.map(({ id }) => id)).not.toContain(side)
    await expect(source.startSideChat("frost", "person")).rejects.toMatchObject({
      reason: "unavailable",
    })
    await source.archive("frost", "person")
    await expect(source.chatFate?.(side)).resolves.toBe("deleted")
  })

  it("pins, archives and marks read, emitting each change", async () => {
    const { source, updates } = started()
    await source.setPinned("frost", false, "agent")
    expect(updates.at(-1)).toMatchObject({
      kind: "session",
      session: { id: "frost", pinned: false },
    })
    await source.markRead("signing")
    expect(updates.at(-1)).toMatchObject({ kind: "session", session: { unread: false } })
    await source.archive("frost", "person")
    expect(updates.at(-1)).toMatchObject({ kind: "session-removed", sessionId: "frost" })
    expect(source.audit().map((d) => [d.action, d.initiator, d.outcome])).toEqual([
      ["unpin", "agent", "taken"],
      ["archive", "person", "taken"],
    ])
    const [unpin, archive] = source.audit()
    expect(unpin.before).toMatchObject({ pinned: true })
    expect(archive.before).toMatchObject({ pinned: false })
    expect(archive.before?.revision).toBeGreaterThan(unpin.before?.revision ?? 0)
    expect(unpin.settledAt).toBeDefined()
    await expect(source.transcript("frost")).rejects.toMatchObject({
      reason: "unknown-session",
    })
  })

  it("records each call against the session as the source found it, calls made at once included", async () => {
    const { source } = started()
    const first = source.setPinned("signing", true, "agent")
    const second = source.setPinned("signing", true, "person")
    const archiving = source.archive("signing", "person")
    const late = source.setPinned("signing", false, "agent")
    await Promise.all([first, second, archiving])
    await expect(late).rejects.toMatchObject({ reason: "unknown-session" })
    const [one, two, archive, unpin] = source.audit()
    expect(one.before).toMatchObject({ pinned: false })
    expect(two.before).toMatchObject({ pinned: true, revision: one.after })
    expect(archive.before?.revision).toBe(two.after)
    expect(archive.after).toBe((two.after ?? 0) + 1)
    expect(unpin).toMatchObject({ before: null, outcome: { refused: "unknown-session" } })
    expect(Object.isFrozen(unpin)).toBe(true)
  })

  it("keeps its record to itself, and records a call a disposed source refuses", async () => {
    const { source } = started()
    const first = source.audit()
    source.dispose()
    await expect(source.deny("notarize", "any", "agent", "deny")).rejects.toMatchObject({
      reason: "unavailable",
    })
    expect(first).toEqual([])
    expect(source.audit()).toMatchObject([
      { sessionId: "notarize", action: "deny", outcome: { refused: "unavailable" } },
    ])
    await expect(source.index()).rejects.toMatchObject({ reason: "unavailable" })
    await expect(source.transcript("notarize")).rejects.toMatchObject({
      reason: "unavailable",
    })
  })

  it("stops every script and emits nothing once disposed", async () => {
    const { source, updates, advance, pending } = started()
    await source.send({
      initiator: "person",
      sessionId: "frost",
      messageId: "m1",
      text: "one",
      model: { provider: "anthropic", modelId: "claude-opus-5" },
    })
    const count = updates.length
    source.dispose()
    expect(pending()).toBe(0)
    advance(20_000)
    await flush()
    expect(updates).toHaveLength(count)
    await expect(
      source.send({
        initiator: "person",
        sessionId: "frost",
        messageId: "m2",
        text: "two",
        model: { provider: "anthropic", modelId: "claude-opus-5" },
      }),
    ).rejects.toMatchObject({ reason: "unavailable" })
    expect(pending()).toBe(0)
  })
})
