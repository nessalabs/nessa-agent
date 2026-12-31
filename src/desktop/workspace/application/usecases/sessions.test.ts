import type { DraftImageLimits } from "../../model/draft-images"
import { draftFateLearned } from "./kept-drafts"
import { describe, expect, it } from "vitest"
import type { TurnMessage } from "../../model/transcript"
import { emptyTranscript } from "../../model/transcript"
import { qualifyEntityId } from "../../model/gateway-id"
import { astra, shownIn, summary, testIndex, listedWorkspace } from "../../testing"
import {
  modelForNextTurn,
  speakingSession,
  type WorkspaceState,
} from "../workspace-state"
import { speechBegan, speechEnded, spokenMark } from "./composer-speech"
import { createDraft, openSession } from "./panes"
import {
  approvalAnswering,
  approvalFailed,
  chooseModel,
  composerDraftKept,
  composerImagesAdded,
  composerTextChanged,
  messageDelivered,
  messageResent,
  messageSent,
  sendFailed,
  sessionRead,
  unsentDiscarded as unsentDiscardedWithin,
} from "./sessions"
import {
  indexLoaded,
  indexRequested,
  sessionRemoved,
  transcriptLoaded,
  updateReceived,
} from "./updates"

const imageLimits: DraftImageLimits = {
  images: 10,
  bytes: 100,
  totalBytes: 1_000,
  types: ["image/png"],
  files: 10,
  fileBytes: 1_000,
}
const unsentDiscarded = (
  state: WorkspaceState,
  unsent: { sessionId: string; messageId: string },
) => unsentDiscardedWithin(state, unsent, imageLimits)

const loaded = () =>
  indexLoaded(listedWorkspace, {
    index: testIndex(),
    draftId: "unused",
    read: "r",
  })

const shown = (state: WorkspaceState) => shownIn(state.panes)

const message = (id: string, text: string, at = 500): TurnMessage => ({
  id,
  role: "user",
  at,
  parts: [{ kind: "text", text }],
  delivery: { state: "sending" },
})

describe("sending", () => {
  it("starts a draft with its first message: titled, listed at revision 0, running, keeping its id", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const sent = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "fix the rain. then the steam"),
    })
    expect(sent.drafts).toEqual({})
    expect(sent.sessions.new).toMatchObject({
      title: "Fix the rain",
      status: "running",
      channelId: "desktop",
      revision: 0,
    })
    expect(sent.outbox.new.map((m) => m.id)).toEqual(["m1"])
    expect(sent.transcripts.new).toBeUndefined()
    expect(shown(sent)).toEqual(["new"])
  })

  it("puts a message in the outbox, leaving the source's session and conversation as they were", () => {
    const withC = transcriptLoaded(loaded(), {
      transcript: { ...emptyTranscript("c"), revision: 1 },
    })
    const sent = messageSent(withC, {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "again", 700),
    })
    expect(sent.sessions.c).toBe(withC.sessions.c)
    expect(sent.transcripts.c).toBe(withC.transcripts.c)
    expect(sent.outbox.c).toHaveLength(1)
  })

  it("keeps a sent message through any replacement until the source's conversation holds it", () => {
    const shownC = openSession(loaded(), { sessionId: "c" })
    const sent = messageSent(shownC, {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "hi"),
    })
    const read = transcriptLoaded(sent, {
      transcript: { ...emptyTranscript("c"), revision: 5 },
    })
    expect(read.outbox.c.map((m) => m.id)).toEqual(["m1"])
    const held = updateReceived(read, {
      update: {
        kind: "transcript",
        transcript: {
          ...emptyTranscript("c"),
          revision: 6,
          messages: [{ ...message("m1", "hi"), delivery: undefined }],
        },
      },
    })
    expect(held.outbox.c).toBeUndefined()
    expect(held.transcripts.c.messages.map((m) => m.id)).toEqual(["m1"])
  })

  it("ignores a message to a session it does not have", () => {
    const state = loaded()
    expect(
      messageSent(state, {
        initiator: "person",
        sessionId: "missing",
        message: message("m", "x"),
      }),
    ).toBe(state)
  })

  it("clears the sending mark once delivered, and only a sending one", () => {
    const sent = messageSent(loaded(), {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "hi"),
    })
    const delivered = messageDelivered(sent, { sessionId: "c", messageId: "m1" })
    expect(delivered.outbox.c[0].delivery).toBeUndefined()
    expect(messageDelivered(delivered, { sessionId: "c", messageId: "m1" })).toBe(
      delivered,
    )
    expect(messageDelivered(delivered, { sessionId: "missing", messageId: "m1" })).toBe(
      delivered,
    )
  })

  it("marks a refused message not sent, with the reason, leaving the source's session as it said", () => {
    const sent = messageSent(loaded(), {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "hi"),
    })
    const failed = sendFailed(sent, {
      sessionId: "c",
      messageId: "m1",
      reason: "unavailable",
    })
    expect(failed.outbox.c[0].delivery).toEqual({
      state: "failed",
      reason: "unavailable",
    })
    expect(failed.sessions.c).toBe(sent.sessions.c)
  })

  it("puts a session the source never began at rest when its first message is refused", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const sent = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "hi"),
    })
    const failed = sendFailed(sent, {
      sessionId: "new",
      messageId: "m1",
      reason: "unavailable",
    })
    expect(failed.sessions.new).toMatchObject({ status: "idle", revision: 0 })
  })

  it("shows a session the source never began running while a message that starts it is on its way", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const sent = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "hi"),
    })
    const refused = sendFailed(sent, {
      sessionId: "new",
      messageId: "m1",
      reason: "unavailable",
    })
    expect(refused.sessions.new.status).toBe("idle")
    const again = messageSent(refused, {
      initiator: "person",
      sessionId: "new",
      message: message("m2", "again"),
    })
    expect(again.sessions.new.status).toBe("running")
    const resent = messageResent(refused, { sessionId: "new", messageId: "m1" })
    expect(resent.sessions.new.status).toBe("running")
    expect(resent.outbox.new).toEqual([{ ...message("m1", "hi"), observedInput: null }])
  })

  it("keeps a session the source never began running while another message may still begin it", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const first = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "one"),
    })
    const delivered = messageDelivered(first, { sessionId: "new", messageId: "m1" })
    const second = messageSent(delivered, {
      initiator: "person",
      sessionId: "new",
      message: message("m2", "two"),
    })
    const refused = sendFailed(second, {
      sessionId: "new",
      messageId: "m2",
      reason: "unavailable",
    })
    expect(refused.sessions.new.status).toBe("running")
    const sending = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "one"),
    })
    const alsoSent = messageSent(sending, {
      initiator: "person",
      sessionId: "new",
      message: message("m2", "two"),
    })
    expect(
      sendFailed(alsoSent, { sessionId: "new", messageId: "m2", reason: "unavailable" })
        .sessions.new.status,
    ).toBe("running")
  })

  it("sends a refused message again in its place, and only a refused one", () => {
    const one = messageSent(loaded(), {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "one"),
    })
    const two = messageSent(one, {
      initiator: "person",
      sessionId: "c",
      message: message("m2", "two"),
    })
    const refused = sendFailed(two, {
      sessionId: "c",
      messageId: "m1",
      reason: "unavailable",
    })
    const resent = messageResent(refused, { sessionId: "c", messageId: "m1" })
    expect(resent.outbox.c.map((m) => [m.id, m.delivery?.state])).toEqual([
      ["m1", "sending"],
      ["m2", "sending"],
    ])
    expect(messageResent(two, { sessionId: "c", messageId: "m1" })).toBe(two)
  })

  it("lets a refused message go, and only a refused one", () => {
    const sent = messageSent(loaded(), {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "hi"),
    })
    expect(unsentDiscarded(sent, { sessionId: "c", messageId: "m1" })).toBe(sent)
    const failed = sendFailed(sent, {
      sessionId: "c",
      messageId: "m1",
      reason: "unavailable",
    })
    expect(
      unsentDiscarded(failed, { sessionId: "c", messageId: "m1" }).outbox.c,
    ).toBeUndefined()
  })

  it("keeps a refused message when a newer conversation arrives without it", () => {
    const sent = messageSent(loaded(), {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "hi"),
    })
    const failed = sendFailed(sent, {
      sessionId: "c",
      messageId: "m1",
      reason: "unavailable",
    })
    const newer = updateReceived(failed, {
      update: {
        kind: "transcript",
        transcript: { ...emptyTranscript("c"), revision: 9 },
      },
    })
    expect(newer.outbox.c[0].delivery?.state).toBe("failed")
  })
})

describe("what the person changes", () => {
  it("chooses a draft model and stages one for an established conversation", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const draftChosen = chooseModel(drafted, { sessionId: "new", model: astra })
    expect(draftChosen.drafts.new.model).toEqual(astra)
    expect(modelForNextTurn(draftChosen, "new")).toEqual(astra)
    const state = loaded()
    const chosen = chooseModel(state, { sessionId: "a", model: astra })
    expect(chosen.sessions.a).toBe(state.sessions.a)
    expect(chosen.stagedModels.a).toEqual(astra)
    expect(modelForNextTurn(chosen, "a")).toEqual(astra)
    expect(modelForNextTurn(state, "a")).toEqual(state.sessions.a.model)
    expect(modelForNextTurn(state, "missing")).toBeUndefined()
    expect(chooseModel(state, { sessionId: "missing", model: astra })).toBe(state)
    const back = chooseModel(chosen, { sessionId: "a", model: state.sessions.a.model })
    expect(back.stagedModels.a).toEqual(state.sessions.a.model)
    expect(modelForNextTurn(back, "a")).toEqual(state.sessions.a.model)
    const other = updateReceived(chosen, {
      update: {
        kind: "session",
        session: summary("a", "desktop", 901, "running", { revision: 2 }),
      },
    })
    expect(other.stagedModels.a).toEqual(astra)
    const same = updateReceived(other, {
      update: {
        kind: "session",
        session: summary("a", "desktop", 902, "running", { model: astra, revision: 3 }),
      },
    })
    expect(same.stagedModels.a).toEqual(astra)
    expect(modelForNextTurn(same, "a")).toEqual(astra)
  })

  it("holds an answer beside the approval while it is on its way, and why it failed", () => {
    const approval = {
      id: "ap",
      command: "cargo test",
      reason: "Runs tests.",
      origin: { kind: "agent" } as const,
      options: [],
      ask: "tool" as const,
    }
    const state = transcriptLoaded(loaded(), {
      transcript: { ...emptyTranscript("b"), revision: 1, approvals: [approval] },
    })
    const answering = approvalAnswering(state, {
      sessionId: "b",
      approvalId: "ap",
      token: "t1",
    })
    expect(answering.answers.b).toEqual([{ approvalId: "ap", token: "t1" }])
    expect(answering.transcripts.b).toBe(state.transcripts.b)
    const failed = approvalFailed(answering, {
      sessionId: "b",
      approvalId: "ap",
      token: "t1",
      reason: "not-waiting",
    })
    expect(failed.answers.b[0]).toEqual({
      approvalId: "ap",
      token: "t1",
      failure: "not-waiting",
    })
    expect(
      approvalFailed(answering, {
        sessionId: "b",
        approvalId: "ap",
        token: "t0",
        reason: "unavailable",
      }),
    ).toBe(answering)
    expect(
      approvalFailed(answering, {
        sessionId: "b",
        approvalId: "other",
        token: "t1",
        reason: "not-waiting",
      }),
    ).toBe(answering)
    const again = approvalAnswering(failed, {
      sessionId: "b",
      approvalId: "ap",
      token: "t2",
    })
    expect(again.answers.b[0].failure).toBeUndefined()
  })

  it("lets an answer go once the source's conversation no longer asks", () => {
    const approval = {
      id: "ap",
      command: "cargo test",
      reason: "Runs tests.",
      origin: { kind: "agent" } as const,
      options: [],
      ask: "tool" as const,
    }
    const state = transcriptLoaded(openSession(loaded(), { sessionId: "b" }), {
      transcript: { ...emptyTranscript("b"), revision: 1, approvals: [approval] },
    })
    const answering = approvalAnswering(state, {
      sessionId: "b",
      approvalId: "ap",
      token: "t1",
    })
    const still = updateReceived(answering, {
      update: {
        kind: "transcript",
        transcript: { ...emptyTranscript("b"), revision: 2, approvals: [approval] },
      },
    })
    expect(still.answers.b).toEqual([{ approvalId: "ap", token: "t1" }])
    const answered = updateReceived(still, {
      update: {
        kind: "transcript",
        transcript: { ...emptyTranscript("b"), revision: 3 },
      },
    })
    expect(answered.answers.b).toBeUndefined()
    expect(openSession(still, { sessionId: "a" }).answers.b).toEqual(still.answers.b)
  })

  it("holds an answer to each of a session's approvals, and lets each go on its own", () => {
    const ask = (id: string) => ({
      id,
      command: `run ${id}`,
      reason: "Runs it.",
      origin: { kind: "agent" } as const,
      options: [],
      ask: "tool" as const,
    })
    const both = {
      ...emptyTranscript("b"),
      revision: 1,
      approvals: [ask("one"), ask("two")],
    }
    const state = transcriptLoaded(openSession(loaded(), { sessionId: "b" }), {
      transcript: both,
    })
    const first = approvalAnswering(state, {
      sessionId: "b",
      approvalId: "one",
      token: "t1",
    })
    const second = approvalAnswering(first, {
      sessionId: "b",
      approvalId: "two",
      token: "t2",
    })
    expect(second.answers.b).toEqual([
      { approvalId: "one", token: "t1" },
      { approvalId: "two", token: "t2" },
    ])
    const refused = approvalFailed(second, {
      sessionId: "b",
      approvalId: "one",
      token: "t1",
      reason: "not-waiting",
    })
    expect(refused.answers.b).toEqual([
      { approvalId: "one", token: "t1", failure: "not-waiting" },
      { approvalId: "two", token: "t2" },
    ])
    const settled = updateReceived(second, {
      update: {
        kind: "transcript",
        transcript: { ...both, revision: 2, approvals: [ask("two")] },
      },
    })
    expect(settled.answers.b).toEqual([{ approvalId: "two", token: "t2" }])
  })

  it("clears a session's unread mark, changing nothing when it is read", () => {
    const state = updateReceived(loaded(), {
      update: {
        kind: "session",
        session: summary("c", "desktop", 900, "idle", { revision: 5, unread: true }),
      },
    })
    const read = sessionRead(state, { sessionId: "c" })
    expect(read.sessions.c.unread).toBe(false)
    expect(sessionRead(read, { sessionId: "c" })).toBe(read)
    expect(sessionRead(read, { sessionId: "missing" })).toBe(read)
  })

  it("takes a session the source never began back to a new session's home when its last refused message goes", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const sent = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "hi"),
    })
    const refused = sendFailed(sent, {
      sessionId: "new",
      messageId: "m1",
      reason: "unavailable",
    })
    const chosen = chooseModel(refused, { sessionId: "new", model: astra })
    expect(chosen).toBe(refused)
    const discarded = unsentDiscarded(chosen, { sessionId: "new", messageId: "m1" })
    expect(discarded.sessions.new).toBeUndefined()
    expect(discarded.chosenModels).toEqual({})
    expect(discarded.drafts.new).toEqual({ id: "new", channelId: "desktop" })
    expect(modelForNextTurn(discarded, "new")).toEqual(refused.sessions.new.model)
    expect(
      chooseModel(discarded, { sessionId: "new", model: astra }).drafts.new.model,
    ).toEqual(astra)
    expect(shown(discarded)).toEqual(["new"])
  })

  it("keeps listening when a refused first message is discarded", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const refused = sendFailed(
      messageSent(drafted, {
        initiator: "person",
        sessionId: "new",
        message: message("m1", "hi"),
      }),
      { sessionId: "new", messageId: "m1", reason: "unavailable" },
    )
    const typed = composerTextChanged(refused, { sessionId: "new", text: "And" })
    const mark = spokenMark(typed, "new", 3)
    const speaking = speechBegan(typed, { sessionId: "new", mark })
    const discarded = unsentDiscarded(speaking, { sessionId: "new", messageId: "m1" })
    expect(discarded.sessions.new).toBeUndefined()
    expect(speakingSession(discarded)).toBe("new")
    const ended = speechEnded(discarded, { sessionId: "new", words: "More." })
    expect(ended.composerText.new?.text).toBe("And more.")
  })

  it("lets a session the source never began go from the lists when no pane shows it", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const sent = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "hi"),
    })
    const refused = sendFailed(sent, {
      sessionId: "new",
      messageId: "m1",
      reason: "unavailable",
    })
    const elsewhere = openSession(refused, { sessionId: "a" })
    const discarded = unsentDiscarded(elsewhere, { sessionId: "new", messageId: "m1" })
    expect(discarded.sessions.new).toBeUndefined()
    expect(discarded.drafts).toEqual({})
  })

  it("keeps separate composer input when a refused first Talk send is discarded off-pane", () => {
    const attached = {
      id: "image",
      kind: "image" as const,
      name: "test.png",
      mimeType: "image/png",
      size: 1,
      url: "blob:test",
    }
    const draft = createDraft(loaded(), { draftId: "new" })
    const typed = composerTextChanged(draft, { sessionId: "new", text: "Still typing" })
    const withImages = composerImagesAdded(typed, {
      sessionId: "new",
      images: [attached],
    })
    const sent = messageSent(withImages, {
      initiator: "person",
      sessionId: "new",
      message: { ...message("spoken", "Talk text"), spoken: true },
    })
    const refused = sendFailed(sent, {
      sessionId: "new",
      messageId: "spoken",
      reason: "unavailable",
    })
    const elsewhere = openSession(refused, { sessionId: "a" })
    const discarded = unsentDiscarded(elsewhere, {
      sessionId: "new",
      messageId: "spoken",
    })
    expect(discarded.sessions.new).toBeUndefined()
    expect(discarded.outbox.new).toBeUndefined()
    expect(shown(discarded)).toEqual(["a"])
    const recovered = createDraft(discarded, {
      draftId: "another",
      channelId: "desktop",
      restore: true,
    })
    expect(shown(recovered)).toEqual(["new"])
    expect(recovered.composerText.new?.text).toBe("Still typing")
    expect(recovered.composerImages.new).toEqual([attached])
  })

  it("only reopens a stranded Talk draft in its originating gateway", () => {
    const local = testIndex()
    const sectionId = qualifyEntityId("remote", "starred")
    const channelId = qualifyEntityId("remote", "desktop")
    const id = qualifyEntityId("remote", "new")
    const full = {
      ...local,
      sections: [...local.sections, { id: sectionId, name: "Remote" }],
      channels: [...local.channels, { ...local.channels[0], id: channelId, sectionId }],
    }
    const seeded = indexLoaded(
      {
        ...listedWorkspace,
        catalogs: { ...listedWorkspace.catalogs, remote: listedWorkspace.catalogs.local },
      },
      { index: full, draftId: "init", read: "one" },
    )
    const draft = createDraft(seeded, { draftId: id, channelId })
    const typed = composerTextChanged(draft, { sessionId: id, text: "Keep in remote" })
    const sent = messageSent(typed, {
      initiator: "person",
      sessionId: id,
      message: { ...message("spoken", "First Talk turn"), spoken: true },
    })
    const refused = sendFailed(sent, {
      sessionId: id,
      messageId: "spoken",
      reason: "unavailable",
    })
    const elsewhere = openSession(refused, { sessionId: "a" })
    const withoutRemote = indexLoaded(elsewhere, {
      index: local,
      draftId: "init",
      read: "two",
    })
    const discarded = unsentDiscarded(withoutRemote, {
      sessionId: id,
      messageId: "spoken",
    })
    expect(discarded.drafts[id]?.channelId).toBe(channelId)
    const localNew = createDraft(discarded, {
      draftId: "local-new",
      channelId: "desktop",
      restore: true,
    })
    expect(shown(localNew)).toEqual(["local-new"])
    const restored = indexLoaded(localNew, {
      index: full,
      draftId: "init",
      read: "three",
    })
    const remoteNew = createDraft(restored, {
      draftId: "remote-new",
      channelId,
      restore: true,
    })
    expect(shown(remoteNew)).toEqual([id])
    expect(remoteNew.composerText[id]?.text).toBe("Keep in remote")
  })

  it("releases a refused first send when its channel has disappeared", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const sent = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: message("m1", "hi"),
    })
    const refused = sendFailed(sent, {
      sessionId: "new",
      messageId: "m1",
      reason: "unavailable",
    })
    const empty = { sections: [], channels: [], sessions: [] }
    const resynced = indexLoaded(indexRequested(refused, { read: "r" }), {
      index: empty,
      draftId: "fresh",
      read: "r",
    })
    const discarded = unsentDiscarded(resynced, { sessionId: "new", messageId: "m1" })
    expect(discarded.sessions.new).toBeUndefined()
    expect(discarded.drafts.new).toBeUndefined()
    expect(discarded.panes).toBeNull()
  })

  it("keeps a session the source has spoken of listed when its refused message goes", () => {
    const sent = messageSent(loaded(), {
      initiator: "person",
      sessionId: "c",
      message: message("m1", "hi"),
    })
    const refused = sendFailed(sent, {
      sessionId: "c",
      messageId: "m1",
      reason: "unavailable",
    })
    const discarded = unsentDiscarded(refused, { sessionId: "c", messageId: "m1" })
    expect(discarded.sessions.c).toBe(refused.sessions.c)
    expect(discarded.drafts).toEqual({})
  })
})

describe("what is typed and not sent", () => {
  const loadedState = () =>
    indexLoaded(listedWorkspace, { index: testIndex(), draftId: "unused", read: "r" })

  it("is kept beside the session, whoever writes it, and outlives the pane showing another", () => {
    const typed = composerTextChanged(loadedState(), {
      sessionId: "a",
      text: "half a thought",
    })
    const elsewhere = openSession(typed, { sessionId: "c" })
    expect(elsewhere.composerText.a?.text).toBe("half a thought")
    const back = openSession(elsewhere, { sessionId: "a" })
    expect(back.composerText.a).toBe(typed.composerText.a)
  })

  it("keeps nothing for an empty field, or for a session the window does not hold", () => {
    const state = loadedState()
    const typed = composerTextChanged(state, { sessionId: "a", text: "x" })
    expect(composerTextChanged(typed, { sessionId: "a", text: "" }).composerText).toEqual(
      {},
    )
    expect(composerTextChanged(state, { sessionId: "missing", text: "x" })).toBe(state)
    expect(composerTextChanged(state, { sessionId: "constructor", text: "x" })).toBe(
      state,
    )
  })

  it("consumes only the selected composer text", () => {
    const typed = composerTextChanged(loadedState(), {
      sessionId: "a",
      text: "half a thought",
    })
    const byAgent = messageSent(typed, {
      initiator: "agent",
      sessionId: "a",
      message: message("m1", "the agent's words"),
    })
    expect(byAgent.composerText.a).toBe(typed.composerText.a)
    const byPerson = messageSent(typed, {
      initiator: "person",
      sessionId: "a",
      message: message("m2", "half a thought"),
      selection: { draft: typed.composerText.a },
    })
    expect(byPerson.composerText.a).toBeUndefined()
  })

  it("refuses the old selection of a replaced draft with the same text", () => {
    const draft = createDraft(loadedState(), { draftId: "new" })
    const typed = composerTextChanged(draft, { sessionId: "new", text: "the same words" })
    const selection = typed.composerText.new
    const started = messageSent(typed, {
      initiator: "person",
      sessionId: "new",
      message: message("first", selection.text),
      selection: { draft: selection },
    })
    const replaced = composerTextChanged(started, {
      sessionId: "new",
      text: selection.text,
    })
    expect(
      messageSent(replaced, {
        initiator: "person",
        sessionId: "new",
        message: message("stale", selection.text),
        selection: { draft: selection },
      }),
    ).toBe(replaced)
  })

  it("refuses to consume the draft into a non-user row", () => {
    const typed = composerTextChanged(loadedState(), {
      sessionId: "a",
      text: "same words",
    })
    expect(
      messageSent(typed, {
        initiator: "person",
        sessionId: "a",
        message: { ...message("agent", "same words"), role: "agent" },
        selection: { draft: typed.composerText.a },
      }),
    ).toBe(typed)
  })

  it("takes attachment bytes only from the workspace's matching attachment", () => {
    const attachment = {
      id: "attachment",
      kind: "image" as const,
      name: "draft.png",
      mimeType: "image/png",
      size: 1,
      url: "blob:workspace",
    }
    const state = composerImagesAdded(loadedState(), {
      sessionId: "a",
      images: [attachment],
    })
    const sent = messageSent(state, {
      sessionId: "a",
      initiator: "person",
      selection: { draft: undefined, imageIds: [attachment.id] },
      message: {
        ...message("image-send", ""),
        localImages: [{ ...attachment, url: "blob:caller" }],
      },
    })
    expect(sent.outbox.a[0].localImages).toEqual([attachment])
    expect(sent.composerImages.a).toBeUndefined()
  })

  it("waits for the chat's fate with its session removed, and stays with a new session another chat took the pane of", () => {
    const typed = composerTextChanged(loadedState(), { sessionId: "a", text: "x" })
    const removed = sessionRemoved(typed, {
      sessionId: "a",
      revision: 2,
      draftId: "fresh",
    })
    expect(removed.sessions.a).toBeUndefined()
    expect(removed.composerText).toBe(typed.composerText)
    expect(draftFateLearned(removed, { sessionId: "a", fate: "kept" }).composerText).toBe(
      typed.composerText,
    )
    expect(
      draftFateLearned(removed, { sessionId: "a", fate: "deleted" }).composerText,
    ).toEqual({})
    const drafted = composerTextChanged(createDraft(loadedState(), { draftId: "new" }), {
      sessionId: "new",
      text: "y",
    })
    expect(drafted.composerText.new?.text).toBe("y")
    const replaced = openSession(drafted, { sessionId: "c" })
    expect(replaced.composerText.new).toBe(drafted.composerText.new)
  })

  it("clears a kept comment only when the field still holds the revision sent", () => {
    const draft = createDraft(loaded(), { draftId: "new" })
    const typed = composerTextChanged(draft, { sessionId: "new", text: "A note" })
    const sent = typed.composerText.new
    if (!sent) throw new Error("no draft")
    expect(
      composerDraftKept(typed, { sessionId: "new", revision: sent.revision }).composerText
        .new,
    ).toBeUndefined()
    const more = composerTextChanged(typed, {
      sessionId: "new",
      text: "A note, and more",
    })
    const kept = composerDraftKept(more, { sessionId: "new", revision: sent.revision })
    expect(kept).toBe(more)
    expect(kept.composerText.new?.text).toBe("A note, and more")
  })
})
