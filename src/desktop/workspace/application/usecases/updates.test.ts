import { chatNamed, chatSpokenOf } from "../workspace-state"
import type { SessionSummary } from "../../model/workspace-index"
import { describe, expect, it } from "vitest"
import { qualifyEntityId } from "../../model/gateway-id"
import { retention } from "../../model/retention"
import { emptyTranscript, type Transcript } from "../../model/transcript"
import {
  astra,
  roomyGrid as roomy,
  shownIn,
  summary,
  testIndex,
  listedWorkspace,
} from "../../testing"
import {
  modelForNextTurn,
  paneShowingSession,
  sessionOf,
  withSession,
  withSessions,
  type WorkspaceState,
} from "../workspace-state"
import { closePane, createDraft, openBeside, openSession } from "./panes"
import { chooseModel, messageSent } from "./sessions"
import {
  indexFailed,
  indexLoaded,
  indexRequested,
  sessionHeld,
  sessionRemoved,
  shownSessionIds,
  transcriptFailed,
  transcriptLoaded,
  transcriptRetried,
  unreadShown,
  updateReceived,
  updatesReceived,
  chatPlacesHeard,
} from "./updates"

const loaded = () =>
  indexLoaded(listedWorkspace, {
    index: testIndex(),
    draftId: "unused",
    read: "r",
  })

const shown = (state: WorkspaceState) => shownIn(state.panes)

const transcript = (
  sessionId: string,
  revision: number,
  text = `r${revision}`,
): Transcript => ({
  ...emptyTranscript(sessionId),
  revision,
  messages: [
    { id: `m${revision}`, role: "agent", at: revision, parts: [{ kind: "text", text }] },
  ],
})

describe("the index arriving", () => {
  it("opens on the first channel's newest session and discloses what waits", () => {
    const state = loaded()
    expect(state.status).toBe("ready")
    expect(state.view).toEqual({ channelId: "desktop" })
    expect(shown(state)).toEqual(["a"])
    expect(state.tree.expandedChannels).toEqual(["desktop"])
  })

  it("opens on a new session's home when there are no sessions", () => {
    const state = indexLoaded(listedWorkspace, {
      index: { ...testIndex(), sessions: [] },
      draftId: "first",
      read: "r",
    })
    expect(shown(state)).toEqual(["first"])
    expect(state.drafts.first.channelId).toBe("desktop")
  })

  it("AGENTSEL-011: starts the first new session on its channel's model, not the window's", () => {
    const index = testIndex()
    const terra = { provider: "openai", modelId: "gpt-5.6-terra" }
    const state = indexLoaded(listedWorkspace, {
      index: {
        ...index,
        channels: index.channels.map((channel) =>
          channel.id === "desktop"
            ? { ...channel, defaults: { model: terra, access: "ask" as const } }
            : channel,
        ),
        sessions: [],
      },
      draftId: "first",
      read: "r",
    })
    expect(state.drafts.first).toEqual({ id: "first", channelId: "desktop" })
    expect(modelForNextTurn(state, "first")).toEqual(terra)
  })

  it("AGENTSEL-011: an untouched draft follows a later change of its channel's model, a picked one keeps it", () => {
    const index = testIndex()
    const startingOn = (model: { provider: string; modelId: string }) => ({
      ...index,
      channels: index.channels.map((channel) =>
        channel.id === "desktop"
          ? { ...channel, defaults: { model, access: "ask" as const } }
          : channel,
      ),
      sessions: [],
    })
    const terra = { provider: "openai", modelId: "gpt-5.6-terra" }
    const sol = { provider: "openai", modelId: "gpt-5.6-sol" }
    const first = indexLoaded(listedWorkspace, {
      index: startingOn(terra),
      draftId: "first",
      read: "r1",
    })
    const picked = chooseModel(
      createDraft(first, {
        draftId: "second",
        channelId: "desktop",
        beside: "right",
        room: roomy,
      }),
      { sessionId: "second", model: terra },
    )
    const moved = indexLoaded(picked, {
      index: startingOn(sol),
      draftId: "unused",
      read: "r2",
    })
    expect(modelForNextTurn(moved, "first")).toEqual(sol)
    expect(modelForNextTurn(moved, "second")).toEqual(terra)
  })

  it("shows nothing at all with no channels to start in", () => {
    const state = indexLoaded(listedWorkspace, {
      index: { sections: [], channels: [], sessions: [] },
      draftId: "first",
      read: "r",
    })
    expect(state.panes).toBeNull()
    expect(state.status).toBe("ready")
  })

  it("keeps the panes it has when the index is read again", () => {
    const two = openBeside(loaded(), { sessionId: "c", room: roomy })
    const again = indexLoaded(two, {
      index: testIndex(),
      draftId: "x",
      read: "r",
    })
    expect(again.panes).toBe(two.panes)
  })

  it("says why it could not be read", () => {
    const state = indexFailed(listedWorkspace, { reason: "unavailable", read: "r" })
    expect(state.status).toBe("failed")
    expect(state.failure).toBe("unavailable")
    expect(state.failureStages).toBeNull()
  })

  it("keeps both stages when the window and the server disagree, and a new read drops them", () => {
    const state = indexFailed(listedWorkspace, {
      reason: "wrong-stage",
      stages: { bundle: "dev", requested: "prod" },
      read: "r",
    })
    expect(state.failureStages).toEqual({ bundle: "dev", requested: "prod" })
    expect(indexRequested(state, { read: "again" }).failureStages).toBeNull()
    expect(
      indexFailed(listedWorkspace, {
        reason: "not-ready",
        stages: { bundle: "dev", requested: "prod" },
        read: "r",
      }).failureStages,
    ).toBeNull()
  })
})

describe("updates from the source", () => {
  it("replaces or adds a session's summary", () => {
    const changed = summary("a", "desktop", 900, "idle", { revision: 2 })
    const state = updateReceived(loaded(), {
      update: { kind: "session", session: changed },
    })
    expect(state.sessions.a).toBe(changed)
    const added = updateReceived(loaded(), {
      update: { kind: "session", session: summary("z", "gateway", 1) },
    })
    expect(Object.keys(added.sessions)).toContain("z")
  })

  it("files a twin's session under its project, whether heard before or after the twin was known", () => {
    const twin = "gw:box:ch_twin"
    const early = summary("cloudy", twin, 900, "idle", { revision: 3 })
    const before = updateReceived(loaded(), {
      update: { kind: "session", session: early },
    })
    expect(before.sessions.cloudy?.channelId).toBe(twin)
    const index = testIndex()
    const withTwin = {
      ...index,
      channels: index.channels.map((channel) =>
        channel.id === "desktop"
          ? {
              ...channel,
              places: { home: twin, on: { local: "desktop", "gw:box": twin } },
            }
          : channel,
      ),
    }
    const known = indexLoaded(before, {
      index: {
        ...withTwin,
        sessions: [...withTwin.sessions, { ...early, channelId: "desktop" }],
      },
      draftId: "unused",
      read: "r2",
    })
    expect(known.sessions.cloudy?.channelId).toBe("desktop")
    expect(known.sessions.cloudy?.revision).toBe(3)
    const later = updateReceived(known, {
      update: {
        kind: "session",
        session: summary("later", twin, 950, "idle", { revision: 1 }),
      },
    })
    expect(later.sessions.later?.channelId).toBe("desktop")
  })

  it("moves a draft with its project's home, keeping what was typed and its pane", () => {
    const twin = qualifyEntityId("box", "ch_twin")
    const drafted = createDraft(loaded(), { draftId: "d1", channelId: "desktop" })
    expect(drafted.drafts.d1).toBeDefined()
    const typed: WorkspaceState = {
      ...drafted,
      composerText: { d1: { text: "half a thought", revision: 1 } },
    }
    const index = testIndex()
    const switched = (home: string) => ({
      ...index,
      channels: index.channels.map((channel) =>
        channel.id === "desktop"
          ? { ...channel, places: { home, on: { local: "desktop", box: twin } } }
          : channel,
      ),
    })
    const moved = indexLoaded(typed, {
      index: switched(twin),
      draftId: "unused",
      read: "r2",
    })
    const onBox = qualifyEntityId("box", "d1")
    expect(Object.keys(moved.drafts)).toEqual([onBox])
    expect(moved.drafts[onBox]).toMatchObject({ id: onBox, channelId: "desktop" })
    expect(moved.composerText).toEqual({
      [onBox]: { text: "half a thought", revision: 1 },
    })
    expect(paneShowingSession(moved.panes!, onBox)).toBeDefined()
    expect(moved.panes?.focused).toBe(typed.panes?.focused)
    const back = indexLoaded(moved, {
      index: switched("desktop"),
      draftId: "unused",
      read: "r3",
    })
    expect(Object.keys(back.drafts)).toEqual(["d1"])
    expect(back.composerText).toEqual({ d1: { text: "half a thought", revision: 1 } })
  })

  it("holds a conversation's update whether or not it was read yet", () => {
    const update = {
      ...emptyTranscript("a"),
      revision: 1,
      activity: { label: "Thinking", since: 1 },
    }
    const unread = updateReceived(loaded(), {
      update: { kind: "transcript", transcript: update },
    })
    expect(unread.transcripts.a).toBe(update)
  })

  it("refuses a replacement at a revision the source could not have sent", () => {
    const state = loaded()
    for (const revision of [0, -1, 1.5, Number.NaN]) {
      expect(
        updateReceived(state, {
          update: {
            kind: "session",
            session: summary("x", "desktop", 1, "idle", { revision }),
          },
        }),
      ).toBe(state)
      expect(
        updateReceived(state, {
          update: {
            kind: "transcript",
            transcript: { ...emptyTranscript("a"), revision },
          },
        }),
      ).toBe(state)
      expect(sessionRemoved(state, { sessionId: "a", revision, draftId: "fresh" })).toBe(
        state,
      )
    }
  })

  it("closes the pane of a removed session, and starts the last pane over: no pane shows a session that is not there", () => {
    const two = openBeside(loaded(), { sessionId: "c", room: roomy })
    const removed = sessionRemoved(two, { sessionId: "c", revision: 2, draftId: "fresh" })
    expect(shown(removed)).toEqual(["a"])
    expect(Object.keys(removed.sessions)).not.toContain("c")
    const last = sessionRemoved(loaded(), {
      sessionId: "a",
      revision: 2,
      draftId: "fresh",
    })
    expect(shown(last)).toEqual(["fresh"])
    expect(last.drafts.fresh.channelId).toBe("desktop")
    expect(last.sessions.a).toBeUndefined()
    const unknown = loaded()
    const remembered = sessionRemoved(unknown, {
      sessionId: "missing",
      revision: 1,
      draftId: "fresh",
    })
    expect(remembered.sessions).toBe(unknown.sessions)
    expect(remembered.removed).toEqual([{ sessionId: "missing", revision: 1 }])
  })

  it("remembers why a conversation could not be read, until a read it can hold arrives", () => {
    const failed = transcriptFailed(loaded(), {
      sessionId: "a",
      reason: "unknown-session",
    })
    expect(failed.transcriptFailures.a).toBe("unknown-session")
    expect(transcriptLoaded(failed, { transcript: emptyTranscript("a") })).toBe(failed)
    const read = transcriptLoaded(failed, { transcript: transcript("a", 1) })
    expect(read.transcriptFailures).toEqual({})
    expect(read.transcripts.a?.revision).toBe(1)
  })

  it("lists only the shown sessions the source has, drafts never among them", () => {
    const drafted = createDraft(loaded(), {
      draftId: "new",
      beside: "right",
      room: roomy,
    })
    expect(shownSessionIds(drafted)).toEqual(["a"])
    expect(shownSessionIds(listedWorkspace)).toEqual([])
  })
})

describe("what goes with a session", () => {
  it("names the shown sessions still marked unread, the one the workspace opens on included", () => {
    const index = testIndex()
    const state = indexLoaded(listedWorkspace, {
      index: {
        ...index,
        sessions: index.sessions.map((session) =>
          session.id === "a" ? { ...session, unread: true } : session,
        ),
      },
      draftId: "x",
      read: "r",
    })
    expect(unreadShown(state)).toEqual(["a"])
    expect(unreadShown(loaded())).toEqual([])
    expect(unreadShown(listedWorkspace)).toEqual([])
  })

  it("holds no conversation, update or failure for a session it does not list", () => {
    const state = loaded()
    expect(
      updateReceived(state, {
        update: { kind: "transcript", transcript: transcript("missing", 4) },
      }),
    ).toBe(state)
    expect(transcriptLoaded(state, { transcript: transcript("missing", 4) })).toBe(state)
    expect(transcriptFailed(state, { sessionId: "missing", reason: "unavailable" })).toBe(
      state,
    )
  })

  it("lets a listed summary replace a new session's home under the same id", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const listed = updateReceived(drafted, {
      update: { kind: "session", session: summary("new", "desktop", 900, "running") },
    })
    expect(listed.drafts).toEqual({})
    expect(listed.sessions.new.revision).toBe(1)
  })

  it("records no failed read for a session no pane shows, and forgets one when its pane closes", () => {
    const state = loaded()
    expect(transcriptFailed(state, { sessionId: "c", reason: "unavailable" })).toBe(state)
    const two = openBeside(state, { sessionId: "c", room: roomy })
    const failed = transcriptFailed(two, { sessionId: "c", reason: "unavailable" })
    expect(failed.transcriptFailures.c).toBeDefined()
    const closed = closePane(failed, {
      pane: paneShowingSession(failed.panes!, "c")!.key,
    })
    expect(closed.transcriptFailures).toEqual({})
  })

  it("records no failed read once a conversation is held", () => {
    const held = transcriptLoaded(loaded(), { transcript: transcript("a", 3) })
    expect(transcriptFailed(held, { sessionId: "a", reason: "unavailable" })).toBe(held)
  })

  it("carries a model chosen in a home over when the source lists a session under its id", () => {
    const drafted = chooseModel(createDraft(loaded(), { draftId: "new" }), {
      sessionId: "new",
      model: astra,
    })
    const listed = updateReceived(drafted, {
      update: { kind: "session", session: summary("new", "desktop", 900, "running") },
    })
    expect(listed.drafts).toEqual({})
    expect(listed.chosenModels.new).toBeUndefined()
  })

  it("follows the model published by the source after the first message starts a draft", () => {
    const drafted = chooseModel(createDraft(loaded(), { draftId: "new" }), {
      sessionId: "new",
      model: astra,
    })
    const sent = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: { id: "m1", role: "user", at: 1, parts: [{ kind: "text", text: "hi" }] },
    })
    const listed = updateReceived(sent, {
      update: { kind: "session", session: summary("new", "desktop", 900, "running") },
    })
    expect(listed.sessions.new.model).not.toEqual(astra)
    expect(modelForNextTurn(listed, "new")).toEqual(listed.sessions.new.model)
  })

  it("lists a summary the same way whether the index read or the stream brings it", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const reread = indexLoaded(drafted, {
      index: {
        ...testIndex(),
        sessions: [summary("new", "desktop", 900, "running")],
      },
      draftId: "unused",
      read: "r",
    })
    expect(reread.drafts).toEqual({})
    expect(reread.sessions.new.revision).toBe(1)
  })

  it("forgets a failed read once the conversation arrives by update", () => {
    const failed = transcriptFailed(loaded(), { sessionId: "a", reason: "unavailable" })
    const arrived = updateReceived(failed, {
      update: { kind: "transcript", transcript: transcript("a", 2) },
    })
    expect(arrived.transcriptFailures).toEqual({})
  })

  it("closes the pane showing a removed session, and starts the last over under the id given", () => {
    const two = openBeside(loaded(), { sessionId: "c", room: roomy })
    const closed = sessionRemoved(two, { sessionId: "c", revision: 3, draftId: "x" })
    expect(shownIn(closed.panes)).toEqual(["a"])
    const last = sessionRemoved(loaded(), {
      sessionId: "a",
      revision: 3,
      draftId: "fresh",
    })
    expect(shownIn(last.panes)).toEqual(["fresh"])
    expect(last.drafts.fresh.channelId).toBe("desktop")
    const chosen = sessionRemoved(
      { ...loaded(), chosenModels: { a: astra } },
      { sessionId: "a", revision: 3, draftId: "fresh" },
    )
    expect(chosen.drafts.fresh.model).toEqual(loaded().sessions.a.model)
    const elsewhere = sessionRemoved(
      { ...loaded(), view: { channelId: "gateway" } },
      { sessionId: "a", revision: 3, draftId: "fresh" },
    )
    expect(elsewhere.view).toEqual({ channelId: "gateway" })
  })

  it("drops an answer and a chosen model with a removed session", () => {
    const state = {
      ...loaded(),
      answers: { c: [{ approvalId: "ap", token: "t1" }] },
      chosenModels: { c: testIndex().sessions[3].model },
    }
    const removed = sessionRemoved(state, {
      sessionId: "c",
      revision: 3,
      draftId: "fresh",
    })
    expect(removed.answers).toEqual({})
    expect(removed.chosenModels).toEqual({})
  })

  it("drops a removed session's conversation, failure and outbox, and a read that outlived it", () => {
    const failed = transcriptFailed(loaded(), { sessionId: "c", reason: "unavailable" })
    const state = { ...failed, transcripts: { c: transcript("c", 2) } }
    const removed = sessionRemoved(state, {
      sessionId: "c",
      revision: 3,
      draftId: "fresh",
    })
    expect(removed.transcripts.c).toBeUndefined()
    expect(removed.transcriptFailures.c).toBeUndefined()
    expect(transcriptLoaded(removed, { transcript: transcript("c", 4) })).toBe(removed)
  })

  it("keeps an open workspace open when a later read of the index fails", () => {
    const state = loaded()
    expect(indexFailed(state, { reason: "unavailable", read: "r" })).toBe(state)
  })

  it("says nothing while the index is read again after a failure", () => {
    const failed = indexFailed(listedWorkspace, { reason: "unavailable", read: "r" })
    expect(indexRequested(failed, { read: "r" })).toMatchObject({
      status: "loading",
      failure: null,
    })
    const ready = loaded()
    expect(indexRequested(ready, { read: "r" })).toMatchObject({
      status: "ready",
      failure: null,
      reading: [{ read: "r", heard: [] }],
    })
  })

  it("does not read a session the source has not spoken of yet", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const started = {
      ...drafted,
      sessions: {
        ...drafted.sessions,
        new: summary("new", "desktop", 1, "running", { revision: 0 }),
      },
      drafts: {},
    }
    expect(shownSessionIds(started)).toEqual([])
  })
})

describe("replacements out of order", () => {
  it("keeps an update that overtook a read, and a read that overtook an update", () => {
    const overtaken = transcriptLoaded(
      updateReceived(loaded(), {
        update: { kind: "transcript", transcript: transcript("a", 5) },
      }),
      { transcript: transcript("a", 3) },
    )
    expect(overtaken.transcripts.a.revision).toBe(5)
    const late = updateReceived(
      transcriptLoaded(loaded(), { transcript: transcript("a", 5) }),
      {
        update: { kind: "transcript", transcript: transcript("a", 3) },
      },
    )
    expect(late.transcripts.a.revision).toBe(5)
  })

  it("applies the same replacement twice without harm", () => {
    const once = transcriptLoaded(loaded(), { transcript: transcript("a", 4) })
    const twice = updateReceived(once, {
      update: { kind: "transcript", transcript: transcript("a", 4) },
    })
    expect(twice.transcripts.a).toEqual(once.transcripts.a)
  })

  it("keeps summaries the stream brought before an older index read", () => {
    const early = updateReceived(listedWorkspace, {
      update: {
        kind: "session",
        session: summary("a", "desktop", 999, "idle", { revision: 7 }),
      },
    })
    const state = indexLoaded(early, {
      index: testIndex(),
      draftId: "x",
      read: "r",
    })
    expect(state.sessions.a).toMatchObject({ status: "idle", revision: 7 })
    expect(state.sessions.b.revision).toBe(1)
  })

  it("does not bring back a session removed before an older index read", () => {
    const removed = sessionRemoved(listedWorkspace, {
      sessionId: "b",
      revision: 2,
      draftId: "fresh",
    })
    const state = indexLoaded(removed, {
      index: testIndex(),
      draftId: "x",
      read: "r",
    })
    expect(state.sessions.b).toBeUndefined()
  })

  it("ignores a removal older than the summary held, and a summary older than a removal", () => {
    const newer = updateReceived(loaded(), {
      update: {
        kind: "session",
        session: summary("b", "desktop", 1, "idle", { revision: 9 }),
      },
    })
    const stale = sessionRemoved(newer, { sessionId: "b", revision: 4, draftId: "fresh" })
    expect(stale).toBe(newer)
    const removed = sessionRemoved(loaded(), {
      sessionId: "c",
      revision: 6,
      draftId: "fresh",
    })
    const older = updateReceived(removed, {
      update: {
        kind: "session",
        session: summary("c", "desktop", 1, "idle", { revision: 5 }),
      },
    })
    expect(older.sessions.c).toBeUndefined()
    const relisted = updateReceived(removed, {
      update: {
        kind: "session",
        session: summary("c", "desktop", 1, "idle", { revision: 7 }),
      },
    })
    expect(relisted.sessions.c.revision).toBe(7)
    expect(relisted.removed).toEqual([])
  })

  it("applies a removal the source repeats once", () => {
    const removed = sessionRemoved(loaded(), {
      sessionId: "c",
      revision: 2,
      draftId: "fresh",
    })
    expect(
      sessionRemoved(removed, { sessionId: "c", revision: 2, draftId: "fresh" }).sessions,
    ).toBe(removed.sessions)
  })

  it("keeps the view it has when the index is read again", () => {
    const viewing = { ...loaded(), view: { channelId: "gateway" } }
    const again = indexLoaded(viewing, {
      index: testIndex(),
      draftId: "x",
      read: "r",
    })
    expect(again.view).toEqual(viewing.view)
  })

  it("retries a refused read only when asked", () => {
    const failed = transcriptFailed(loaded(), { sessionId: "a", reason: "unavailable" })
    expect(transcriptRetried(failed, { sessionId: "a" }).transcriptFailures).toEqual({})
    const state = loaded()
    expect(transcriptRetried(state, { sessionId: "a" })).toBe(state)
  })
})

describe("the index read again: the resync", () => {
  const without = (...ids: string[]) => ({
    ...testIndex(),
    sessions: testIndex().sessions.filter((session) => !ids.includes(session.id)),
  })

  it("takes out a session it no longer lists, closing its pane, and keeps it out", () => {
    const two = openBeside(loaded(), { sessionId: "c", room: roomy })
    const resynced = indexLoaded(indexRequested(two, { read: "r" }), {
      index: without("c"),
      draftId: "x",
      read: "r",
    })
    expect(resynced.sessions.c).toBeUndefined()
    expect(shown(resynced)).toEqual(["a"])
    expect(resynced.removed).toEqual([{ sessionId: "c", revision: 1 }])
    const stale = updateReceived(resynced, {
      update: { kind: "session", session: summary("c", "desktop", 1) },
    })
    expect(stale.sessions.c).toBeUndefined()
    const relisted = updateReceived(resynced, {
      update: {
        kind: "session",
        session: summary("c", "desktop", 1, "idle", { revision: 2 }),
      },
    })
    expect(relisted.sessions.c.revision).toBe(2)
  })

  it("starts the last pane over when the session it shows is no longer listed", () => {
    const resynced = indexLoaded(indexRequested(loaded(), { read: "r" }), {
      index: without("a"),
      draftId: "fresh",
      read: "r",
    })
    expect(shown(resynced)).toEqual(["fresh"])
    expect(resynced.drafts.fresh.channelId).toBe("desktop")
  })

  it("clears the last pane when the source removes its session and all channels", () => {
    const empty = { sections: [], channels: [], sessions: [] }
    const resynced = indexLoaded(indexRequested(loaded(), { read: "r" }), {
      index: empty,
      draftId: "fresh",
      read: "r",
    })
    expect(resynced.panes).toBeNull()
    expect(resynced.sessions.a).toBeUndefined()
    expect(resynced.drafts.fresh).toBeUndefined()

    const streamed = sessionRemoved(
      { ...loaded(), channels: [] },
      {
        sessionId: "a",
        revision: 2,
        draftId: "fresh",
      },
    )
    expect(streamed.panes).toBeNull()
    expect(streamed.sessions.a).toBeUndefined()

    const relisted = { ...streamed, channels: loaded().channels }
    for (const beside of [undefined, "right"] as const)
      expect(
        shown(createDraft(relisted, { draftId: "again", beside, room: roomy })),
      ).toEqual(["again"])
  })

  it("takes an index that contradicts itself as far as it holds together", () => {
    const index = testIndex()
    const taken = indexLoaded(listedWorkspace, {
      index: {
        ...index,
        sections: [...index.sections, index.sections[0]],
        channels: [
          ...index.channels,
          { ...index.channels[0], id: "orphan", sectionId: "gone" },
        ],
        sessions: [...index.sessions, summary("stranded", "orphan", 10)],
      },
      draftId: "x",
      read: "r",
    })
    expect(taken.channels.map((c) => c.id)).not.toContain("orphan")
    expect(taken.sessions.stranded).toBeUndefined()
    expect(taken.sections).toHaveLength(index.sections.length)
  })

  it("takes out a session listed in a channel the index no longer lists", () => {
    const index = testIndex()
    const resynced = indexLoaded(indexRequested(loaded(), { read: "r" }), {
      index: {
        ...index,
        channels: index.channels.filter((channel) => channel.id !== "gateway"),
      },
      draftId: "x",
      read: "r",
    })
    expect(resynced.sessions.d).toBeUndefined()
    expect(Object.keys(resynced.sessions).sort()).toEqual(["a", "b", "c"])
  })

  it("keeps a session the stream brought while the read was on its way", () => {
    const asked = indexRequested(loaded(), { read: "r" })
    const brought = updateReceived(asked, {
      update: { kind: "session", session: summary("z", "gateway", 900) },
    })
    const resynced = indexLoaded(brought, { index: testIndex(), draftId: "x", read: "r" })
    expect(resynced.sessions.z).toBeDefined()
    expect(resynced.reading).toEqual([])
    const early = updateReceived(loaded(), {
      update: { kind: "session", session: summary("z", "gateway", 900) },
    })
    const reread = indexLoaded(indexRequested(early, { read: "r" }), {
      index: testIndex(),
      draftId: "x",
      read: "r",
    })
    expect(reread.sessions.z).toBeUndefined()
  })

  it("keeps what the stream brought for each read asked before it, until that read answers", () => {
    const twice = indexRequested(indexRequested(loaded(), { read: "r1" }), { read: "r2" })
    const brought = updateReceived(twice, {
      update: { kind: "session", session: summary("z", "gateway", 900) },
    })
    const first = indexLoaded(brought, { index: testIndex(), draftId: "x", read: "r1" })
    expect(first.sessions.z).toBeDefined()
    expect(first.reading).toEqual([{ read: "r2", heard: ["z"], outrun: false }])
    const second = indexLoaded(first, { index: testIndex(), draftId: "y", read: "r2" })
    expect(second.sessions.z).toBeDefined()
    expect(second.reading).toEqual([])
  })

  it("takes out what the stream brought before a read was asked, though an older read was on its way", () => {
    const one = indexRequested(loaded(), { read: "r1" })
    const brought = updateReceived(one, {
      update: { kind: "session", session: summary("z", "gateway", 900) },
    })
    const two = indexRequested(brought, { read: "r2" })
    const newer = indexLoaded(two, { index: testIndex(), draftId: "x", read: "r2" })
    expect(newer.sessions.z).toBeUndefined()
    expect(newer.reading).toEqual([{ read: "r1", heard: ["z"], outrun: true }])
    const older = indexLoaded(two, { index: testIndex(), draftId: "x", read: "r1" })
    expect(older.sessions.z).toBeDefined()
    const both = indexLoaded(older, { index: testIndex(), draftId: "y", read: "r2" })
    expect(both.sessions.z).toBeUndefined()
    expect(both.reading).toEqual([])
  })

  it("lets an older read's answer go unread once a newer read's has been applied", () => {
    const two = indexRequested(indexRequested(loaded(), { read: "r1" }), { read: "r2" })
    const withB = {
      ...testIndex(),
      sessions: [...testIndex().sessions, summary("b2", "gateway", 1)],
    }
    const newer = indexLoaded(two, { index: withB, draftId: "x", read: "r2" })
    expect(newer.sessions.b2).toBeDefined()
    const older = indexLoaded(newer, { index: testIndex(), draftId: "y", read: "r1" })
    expect(older.sessions.b2).toBeDefined()
    expect(older.removed).toEqual(newer.removed)
    expect(older.reading).toEqual([])
    const inOrder = indexLoaded(
      indexLoaded(two, { index: testIndex(), draftId: "x", read: "r1" }),
      { index: withB, draftId: "y", read: "r2" },
    )
    expect(inOrder.sessions.b2).toBeDefined()
  })

  it("lets a failed read's notes go with it, and no other read's", () => {
    const two = indexRequested(indexRequested(loaded(), { read: "r1" }), { read: "r2" })
    const failed = indexFailed(two, { reason: "unavailable", read: "r1" })
    expect(failed.reading).toEqual([{ read: "r2", heard: [], outrun: false }])
  })

  it("keeps a session the source has not spoken of yet: it is the window's own", () => {
    const drafted = createDraft(loaded(), { draftId: "new" })
    const started = messageSent(drafted, {
      initiator: "person",
      sessionId: "new",
      message: { id: "m1", role: "user", at: 1, parts: [{ kind: "text", text: "hi" }] },
    })
    const resynced = indexLoaded(indexRequested(started, { read: "r" }), {
      index: testIndex(),
      draftId: "x",
      read: "r",
    })
    expect(resynced.sessions.new.revision).toBe(0)
  })

  it("looks at another channel when the one looked at is no longer listed", () => {
    const index = testIndex()
    const resynced = indexLoaded(indexRequested(loaded(), { read: "r" }), {
      index: {
        ...index,
        channels: index.channels.filter((channel) => channel.id !== "desktop"),
        sessions: index.sessions.filter((session) => session.channelId !== "desktop"),
      },
      draftId: "x",
      read: "r",
    })
    expect(resynced.view).toEqual({ channelId: "empty" })
  })
})

describe("a bounded view replaced by the next", () => {
  it("keeps the next view's messages once, and drops the omitted-history mark when the next view is whole", () => {
    const bounded = transcriptLoaded(loaded(), {
      transcript: {
        ...transcript("a", 4, "recent"),
        history: { omitted: true, unconfirmed: false },
      },
    })
    const next = updateReceived(bounded, {
      update: {
        kind: "transcript",
        transcript: {
          ...transcript("a", 5, "recent"),
          messages: [
            {
              id: "m5",
              role: "agent",
              at: 5,
              parts: [{ kind: "text", text: "recent" }],
            },
            {
              id: "m6",
              role: "user",
              at: 6,
              parts: [{ kind: "text", text: "next" }],
            },
          ],
        },
      },
    })
    const messages = next.transcripts.a?.messages ?? []
    expect(messages.map((message) => message.id)).toEqual(["m5", "m6"])
    expect(new Set(messages.map((message) => message.id)).size).toBe(messages.length)
    expect(next.transcripts.a?.history).toBeUndefined()
  })

  it("leaves a summary at its own revision as it is", () => {
    const state = loaded()
    const held = state.sessions.a
    const again = updateReceived(state, {
      update: {
        kind: "session",
        session: { ...held, title: "Replaced", revision: held.revision },
      },
    })
    expect(again).toBe(state)
    expect(again.sessions.a.title).toBe(held.title)
  })
})

describe("a removal's revision", () => {
  it("is counted against the summary's revision, never the conversation's", () => {
    const held = transcriptLoaded(loaded(), { transcript: transcript("a", 5) })
    const removed = sessionRemoved(held, { sessionId: "a", revision: 2, draftId: "x" })
    expect(removed.sessions.a).toBeUndefined()
    const newer = updateReceived(loaded(), {
      update: {
        kind: "session",
        session: summary("c", "desktop", 1, "idle", { revision: 3 }),
      },
    })
    expect(sessionRemoved(newer, { sessionId: "c", revision: 2, draftId: "x" })).toBe(
      newer,
    )
  })
})

describe("what is kept of sessions no pane shows", () => {
  it("keeps every shown conversation, and the most recently active few of the rest", () => {
    const sessions = Array.from({ length: retention.unshownConversations + 2 }, (_, i) =>
      summary(`s${i}`, "gateway", 1000 + i),
    )
    const state = indexLoaded(listedWorkspace, {
      index: {
        ...testIndex(),
        sessions: [...testIndex().sessions, ...sessions],
      },
      draftId: "x",
      read: "r",
    })
    const held = sessions.reduce(
      (current, session) =>
        updateReceived(current, {
          update: { kind: "transcript", transcript: transcript(session.id, 2) },
        }),
      updateReceived(state, {
        update: { kind: "transcript", transcript: transcript("a", 2) },
      }),
    )
    const kept = Object.keys(held.transcripts)
    expect(kept).toContain("a")
    expect(kept).toHaveLength(retention.unshownConversations + 1)
    expect(kept).not.toContain("s0")
    expect(kept).not.toContain("s1")
    expect(kept).toContain("s2")
  })

  it("keeps the conversation the person had on screen last ahead of more active ones", () => {
    const sessions = Array.from({ length: retention.unshownConversations + 2 }, (_, i) =>
      summary(`s${i}`, "gateway", 1000 + i),
    )
    const listed = indexLoaded(listedWorkspace, {
      index: { ...testIndex(), sessions: [...testIndex().sessions, ...sessions] },
      draftId: "x",
      read: "r",
    })
    const opened = updateReceived(openSession(listed, { sessionId: "s0" }), {
      update: { kind: "transcript", transcript: transcript("s0", 2) },
    })
    const back = openSession(opened, { sessionId: "a" })
    const held = sessions.slice(1).reduce(
      (current, session) =>
        updateReceived(current, {
          update: { kind: "transcript", transcript: transcript(session.id, 2) },
        }),
      back,
    )
    expect(Object.keys(held.transcripts)).toContain("s0")
    expect(Object.keys(held.transcripts)).not.toContain("s1")
  })

  it("keeps and reads a held session's conversation as a shown one's, until it is let go", () => {
    const sessions = Array.from({ length: retention.unshownConversations + 2 }, (_, i) =>
      summary(`s${i}`, "gateway", 1000 + i),
    )
    const listed = indexLoaded(listedWorkspace, {
      index: {
        ...testIndex(),
        sessions: [...testIndex().sessions, ...sessions],
      },
      draftId: "x",
      read: "r",
    })
    const state = sessionHeld(listed, { sessionId: "s0" })
    expect(sessionHeld(state, { sessionId: "s0" })).toBe(state)
    expect(shownSessionIds(state)).toContain("s0")
    const hear = (from: typeof state) =>
      sessions.reduce(
        (current, session) =>
          updateReceived(current, {
            update: { kind: "transcript", transcript: transcript(session.id, 2) },
          }),
        from,
      )
    const held = hear(state)
    expect(Object.keys(held.transcripts)).toContain("s0")
    expect(Object.keys(held.transcripts)).not.toContain("s1")
    const released = sessionHeld(held, { sessionId: null })
    expect(shownSessionIds(released)).not.toContain("s0")
    expect(Object.keys(hear(released).transcripts)).toContain("s0")
  })

  it("keeps a conversation's newest revision when its content is let go, so an older read cannot bring it back", () => {
    const sessions = Array.from({ length: retention.unshownConversations + 1 }, (_, i) =>
      summary(`s${i}`, "gateway", 1000 + i),
    )
    const state = indexLoaded(listedWorkspace, {
      index: { ...testIndex(), sessions: [...testIndex().sessions, ...sessions] },
      draftId: "x",
      read: "r",
    })
    const heard = updateReceived(state, {
      update: { kind: "transcript", transcript: transcript("s0", 10) },
    })
    const evicted = sessions.slice(1).reduce(
      (current, session) =>
        updateReceived(current, {
          update: { kind: "transcript", transcript: transcript(session.id, 2) },
        }),
      heard,
    )
    expect(evicted.transcripts.s0).toBeUndefined()
    expect(evicted.conversationRevisions.s0).toBe(10)
    const late = transcriptLoaded(evicted, { transcript: transcript("s0", 2) })
    expect(late).toBe(evicted)
    expect(late.transcripts.s0).toBeUndefined()
    expect(late.conversationRevisions.s0).toBe(10)
    const showing = openSession(evicted, { sessionId: "s0" })
    const failed = transcriptFailed(showing, { sessionId: "s0", reason: "unavailable" })
    expect(failed.transcriptFailures.s0).toBe("unavailable")
    expect(transcriptLoaded(failed, { transcript: transcript("s0", 2) })).toBe(failed)
    const again = transcript("s0", 10, "s0-message")
    const reread = transcriptLoaded(failed, {
      transcript: {
        ...again,
        activity: { label: "Thinking", since: 10 },
        approvals: [
          {
            id: "ap",
            command: "cargo test",
            reason: "Runs the tests.",
            origin: { kind: "agent" },
            options: [],
            ask: "tool",
          },
        ],
      },
    })
    expect(reread.transcripts.s0?.messages).toEqual(again.messages)
    expect(reread.transcripts.s0?.activity).toEqual({ label: "Thinking", since: 10 })
    expect(reread.transcripts.s0?.approvals[0]?.id).toBe("ap")
    expect(reread.conversationRevisions.s0).toBe(10)
    expect(reread.transcriptFailures.s0).toBeUndefined()
    const heldBody = reread.transcripts.s0
    const same = transcriptLoaded(reread, {
      transcript: transcript("s0", 10, "replaced"),
    })
    expect(same.transcripts.s0).toBe(heldBody)
    const newer = transcriptLoaded(evicted, { transcript: transcript("s0", 11) })
    expect(newer.transcripts.s0).toBeUndefined()
    expect(newer.conversationRevisions.s0).toBe(11)
    const gone = sessionRemoved(evicted, {
      sessionId: "s0",
      revision: 1001,
      draftId: "y",
    })
    expect(gone.conversationRevisions.s0).toBeUndefined()
  })

  it("remembers the newest removals, up to its limit", () => {
    const removed = Array.from({ length: retention.removals + 1 }, (_, i) => i).reduce(
      (state, i) =>
        sessionRemoved(state, { sessionId: `gone-${i}`, revision: 1, draftId: "x" }),
      loaded(),
    )
    expect(removed.removed).toHaveLength(retention.removals)
    expect(removed.removed[0].sessionId).toBe("gone-1")
    expect(removed.removed.at(-1)?.sessionId).toBe(`gone-${retention.removals}`)
  })
})

describe("FOLDERLINK-004: a chat on a box that asks for a folder", () => {
  const asking = (askId: string | null) => ({
    places: [
      {
        sessionId: "a",
        work: "there" as const,
        boxId: "box-1",
        trouble: null,
        told: null,
        folderAsk: askId === null ? null : { askId, path: "/figures", why: "to compare" },
      },
    ],
  })
  const statusOf = (state: WorkspaceState) => state.sessions.a?.status

  it("needs the person while it asks, without a newer summary, and then stands as before", () => {
    const before = loaded()
    const own = statusOf(before)
    expect(own).not.toBe("needs-you")
    const asked = chatPlacesHeard(before, asking("q1"))
    expect(statusOf(asked)).toBe("needs-you")
    const replaced = chatPlacesHeard(asked, asking("q2"))
    expect(statusOf(replaced)).toBe("needs-you")
    const answered = chatPlacesHeard(replaced, asking(null))
    expect(answered.sessions.a).toEqual(before.sessions.a)
  })

  it("keeps what the source says of it meanwhile for after the answer", () => {
    const asked = chatPlacesHeard(loaded(), asking("q1"))
    const session = { ...summary("a", "gateway", 900, "idle"), revision: 90 }
    const heard = updateReceived(asked, { update: { kind: "session", session } })
    expect(statusOf(heard)).toBe("needs-you")
    expect(statusOf(chatPlacesHeard(heard, asking(null)))).toBe("idle")
  })

  it("still needs the person when the source says so itself", () => {
    const session = { ...summary("a", "gateway", 900, "needs-you"), revision: 90 }
    const own = updateReceived(loaded(), { update: { kind: "session", session } })
    const asked = chatPlacesHeard(own, asking("q1"))
    expect(statusOf(chatPlacesHeard(asked, asking(null)))).toBe("needs-you")
  })

  it("is marked by a first list that brings the question, and unmarked by the next", () => {
    const list = (askId: string | null) => {
      return { ...testIndex(), chatPlaces: asking(askId).places }
    }
    const read = (state: WorkspaceState, askId: string | null) =>
      indexLoaded(indexRequested(state, { read: "again" }), {
        index: list(askId),
        draftId: "x",
        read: "again",
      })
    const asked = read(loaded(), "q1")
    expect(statusOf(asked)).toBe("needs-you")
    expect(statusOf(read(asked, null))).toBe(statusOf(loaded()))
  })
})

describe("CHATMOVE-009: a chat that runs somewhere else now", () => {
  const elsewhere = (id: string, revision: number) => ({
    ...summary(id, "gateway", 900),
    gatewayId: "gw-box",
    revision,
  })
  const hear = (state: WorkspaceState, session: SessionSummary) =>
    updateReceived(state, { update: { kind: "session", session } })

  it("keeps its pane, what is typed, its open view and its words until new ones come", () => {
    const view = {
      kind: "decisions",
      sessionId: "a",
      askId: null,
      sideChat: false,
      sidebarHidden: false,
    } as const
    const open = transcriptLoaded(loaded(), { transcript: transcript("a", 1) })
    const typed = {
      ...open,
      composerText: { a: { text: "half a thought", revision: 1 } },
      chatDetails: { ...open.chatDetails, view },
    }
    const state = hear(typed, elsewhere("a", 90))
    expect(state.sessions["a"]?.gatewayId).toBe("gw-box")
    expect(shown(state)).toEqual(shown(typed))
    expect(state.composerText).toBe(typed.composerText)
    expect(state.chatDetails).toBe(typed.chatDetails)
    expect(state.transcripts["a"]).toBe(typed.transcripts["a"])
  })

  it("forgets the words of a chat nobody looks at, so they are read where it is", () => {
    const base = transcriptLoaded(loaded(), { transcript: transcript("b", 1) })
    expect(shown(base)).not.toContain("b")
    expect(base.transcripts["b"]).toBeDefined()
    const state = hear(base, elsewhere("b", 90))
    expect(state.transcripts["b"]).toBeUndefined()
  })

  it("says a read failed where it runs now, though older words are held", () => {
    const open = transcriptLoaded(loaded(), { transcript: transcript("a", 1) })
    const fail = { sessionId: "a", reason: "unavailable" } as const
    expect(transcriptFailed(open, fail)).toBe(open)
    const moved = hear(
      { ...open, transcripts: { a: { ...transcript("a", 1), gatewayId: "local" } } },
      elsewhere("a", 90),
    )
    expect(transcriptFailed(moved, fail).transcriptFailures["a"]).toBe("unavailable")
  })

  it("tries again to read a chat that could not be read where it was", () => {
    const failed = transcriptFailed(loaded(), { sessionId: "a", reason: "unavailable" })
    expect(failed.transcriptFailures["a"]).toBe("unavailable")
    expect(hear(failed, elsewhere("a", 90)).transcriptFailures["a"]).toBeUndefined()
  })

  it("opens the one chat when its box names it", () => {
    const cloudBox = { boxId: "box-1", cloud: "boat" as const }
    const known = {
      ...loaded(),
      gateways: { "gw-box": { gatewayId: "gw-box", cloudBox } },
    } as unknown as WorkspaceState
    const placed = chatPlacesHeard(known, {
      places: [{ sessionId: "b", work: "here", boxId: null, trouble: null, told: null }],
    })
    const there = qualifyEntityId("gw-box", "b")
    expect(shown(openSession(placed, { sessionId: there }))).toContain("b")
    expect(chatNamed(placed, qualifyEntityId("gw-box", "c"))).toBe(
      qualifyEntityId("gw-box", "c"),
    )
  })
  it("[THREAD-016|test|own-words-open-the-chat] finds the chat a reply names from where its own chat runs or began", () => {
    const there = qualifyEntityId("gw-box", "x")
    const state = loaded()
    const row = state.sessions["b"]!
    const known = {
      ...state,
      gateways: {
        "gw-box": { gatewayId: "gw-box", cloudBox: { boxId: "box-1", cloud: "boat" } },
      },
      sessions: {
        ...state.sessions,
        a: { ...state.sessions["a"]!, gatewayId: "gw-box" },
        [there]: { ...row, id: there, gatewayId: "gw-box" },
      },
    } as unknown as WorkspaceState
    const moved = chatPlacesHeard(known, {
      places: [{ sessionId: "a", work: "here", boxId: null, trouble: null, told: null }],
    })
    expect(chatSpokenOf(moved, "a", "x")?.id).toBe(there)
    expect(chatSpokenOf(moved, "a", "b")?.id).toBe("b")
    expect(chatSpokenOf(moved, there, "a")?.id).toBe("a")
    expect(chatSpokenOf(moved, "b", "x")).toBeUndefined()
    expect(chatSpokenOf(moved, there, "b")).toBeUndefined()
    expect(chatSpokenOf(moved, "a", "constructor")).toBeUndefined()
  })
})

describe("batched session summary updates", () => {
  const applyOneByOne = (
    initial: WorkspaceState,
    batches: readonly (readonly SessionSummary[])[],
  ): WorkspaceState =>
    batches.reduce(
      (state, batch) =>
        batch.reduce(
          (current, session) =>
            updateReceived(current, { update: { kind: "session", session } }),
          state,
        ),
      initial,
    )

  const applyBatched = (
    initial: WorkspaceState,
    batches: readonly (readonly SessionSummary[])[],
  ): WorkspaceState =>
    batches.reduce((state, sessions) => updatesReceived(state, { sessions }), initial)

  it("matches sequential updateReceived across page boundaries, duplicates, removals, guests, relocations, and pending reads", () => {
    let base = loaded()
    base = createDraft(base, {
      draftId: "draft-1",
      channelId: "desktop",
      beside: "right",
      room: roomy,
    })
    base = chooseModel(base, {
      sessionId: "draft-1",
      model: { provider: "openai", modelId: "gpt-5.6-terra" },
    })
    base = transcriptLoaded(base, { transcript: transcript("a", 5) })
    base = transcriptLoaded(base, { transcript: transcript("b", 5) })
    base = transcriptFailed(base, { sessionId: "a", reason: "unavailable" })
    base = sessionRemoved(base, { sessionId: "c", revision: 4, draftId: "unused" })
    base = indexRequested(base, { read: "r1" })
    base = indexRequested(base, { read: "r2" })

    const guest1: SessionSummary = {
      ...summary("g1", "desktop", 800, "idle", { revision: 2 }),
      access: "read",
    }
    const guest1Newer: SessionSummary = {
      ...summary("g1", "desktop", 850, "running", { revision: 3 }),
      access: "read",
    }

    const page1: SessionSummary[] = [
      summary("dup", "desktop", 100, "idle", { revision: 2 }),
      summary("dup", "desktop", 200, "running", { revision: 5 }),
      summary("dup", "desktop", 150, "idle", { revision: 3 }),
      summary("c", "gateway", 300, "idle", { revision: 4 }),
      summary("c", "gateway", 350, "running", { revision: 5 }),
      guest1,
      { ...summary("a", "desktop", 900, "idle", { revision: 6 }), gatewayId: "gw-box" },
      { ...summary("b", "desktop", 905, "idle", { revision: 6 }), gatewayId: "gw-box" },
      summary("draft-1", "desktop", 910, "idle", { revision: 2 }),
      summary("invalid", "desktop", 915, "idle", { revision: 0 }),
    ]

    const page2: SessionSummary[] = [
      summary("dup", "desktop", 250, "idle", { revision: 4 }),
      guest1Newer,
      summary("new-chat", "gateway", 950, "idle", { revision: 1 }),
    ]

    const sequential = applyOneByOne(base, [page1, page2])
    const batched = applyBatched(base, [page1, page2])

    expect(batched).toEqual(sequential)
    expect(batched.sessions.dup?.revision).toBe(5)
    expect(batched.sessions.c?.revision).toBe(5)
    expect(batched.removed).toEqual([])
    expect(batched.guests.g1?.revision).toBe(3)
    expect(batched.sessions.a?.gatewayId).toBe("gw-box")
    expect(batched.transcripts.a).toBeDefined()
    expect(batched.transcriptFailures.a).toBeUndefined()
    expect(batched.transcripts.b).toBeUndefined()
    expect(batched.drafts["draft-1"]).toBeUndefined()
    expect(batched.chosenModels["draft-1"]).toBeUndefined()
    expect(batched.reading[0].heard).toEqual(sequential.reading[0].heard)

    const afterIndexSequential = indexLoaded(sequential, {
      index: testIndex(),
      draftId: "unused",
      read: "r1",
    })
    const afterIndexBatched = indexLoaded(batched, {
      index: testIndex(),
      draftId: "unused",
      read: "r1",
    })
    expect(afterIndexBatched).toEqual(afterIndexSequential)
    expect(afterIndexBatched.sessions["new-chat"]?.revision).toBe(1)
  })

  it("returns the exact same state and session tables when a batch has no effective changes", () => {
    const base = indexRequested(
      sessionRemoved(loaded(), { sessionId: "c", revision: 5, draftId: "unused" }),
      { read: "r1" },
    )
    const unchanged = updatesReceived(base, {
      sessions: [
        base.sessions.a!,
        { ...base.sessions.b!, revision: 1 },
        summary("c", "gateway", 500, "idle", { revision: 5 }),
        summary("bad", "desktop", 500, "idle", { revision: 0 }),
      ],
    })
    expect(unchanged).toBe(base)
    expect(unchanged.sessions).toBe(base.sessions)
    expect(unchanged.guests).toBe(base.guests)
    expect(unchanged.reading).toBe(base.reading)
    expect(updatesReceived(base, { sessions: [] })).toBe(base)
  })

  it("handles 2,000 sessions in bounded batches with exact parity and deduplicated pending reads", () => {
    const base = indexRequested(loaded(), { read: "r-scale" })
    const total = 2_000
    const batchSize = 128
    const all = Array.from({ length: total }, (_, index) =>
      summary(`scale-${index}`, "desktop", 10_000 + index, "idle", { revision: 2 }),
    )
    const chunks: SessionSummary[][] = []
    for (let offset = 0; offset < all.length; offset += batchSize) {
      chunks.push(all.slice(offset, offset + batchSize))
    }

    const batched = applyBatched(base, chunks)
    expect(Object.keys(batched.sessions)).toHaveLength(
      Object.keys(base.sessions).length + total,
    )
    expect(batched.reading[0].heard).toHaveLength(total)
    expect(new Set(batched.reading[0].heard).size).toBe(total)
    expect(batched.sessions["scale-0"]?.revision).toBe(2)
    expect(batched.sessions["scale-1999"]?.revision).toBe(2)

    const repeated = applyBatched(batched, chunks)
    expect(repeated).toBe(batched)
    expect(repeated.sessions).toBe(batched.sessions)
  })

  it("places summaries through one batch-capable owner across withSession, withSessions, and updatesReceived", () => {
    const moving = chatPlacesHeard(loaded(), {
      places: [
        {
          sessionId: "m1",
          work: "here",
          boxId: null,
          trouble: null,
          told: null,
          folderAsk: { askId: "a1", path: "/tmp", why: "read" },
        },
      ],
    })
    const own = summary("m1", "desktop", 900, "idle", { revision: 2 })
    const guest: SessionSummary = {
      ...summary("g-place", "desktop", 901, "idle", { revision: 2 }),
      access: "read",
    }
    const viaSingle = withSession(withSession(moving, own), guest)
    const viaBatch = withSessions(moving, [own, guest])
    const viaUpdates = updatesReceived(moving, { sessions: [own, guest] })
    expect(viaBatch).toEqual(viaSingle)
    expect(viaUpdates).toEqual(viaSingle)
    expect(viaBatch.sessions.m1?.status).toBe("needs-you")
    expect(viaBatch.sessions.m1?.statusWithoutAsk).toBe("idle")
    expect(viaBatch.guests["g-place"]?.revision).toBe(2)
    expect(
      withSessions(viaBatch, [viaBatch.sessions.m1!, viaBatch.guests["g-place"]!]),
    ).toBe(viaBatch)
  })

  it("preserves __proto__ as an own property in sessions and guests tables", () => {
    const base = loaded()
    const protoSession = summary("__proto__", "desktop", 900, "idle", { revision: 2 })
    const afterSession = updatesReceived(base, { sessions: [protoSession] })
    expect(Object.hasOwn(afterSession.sessions, "__proto__")).toBe(true)
    expect(Object.getPrototypeOf(afterSession.sessions)).toBe(Object.prototype)
    expect(sessionOf(afterSession, "__proto__")).toBe(protoSession)

    const protoGuest: SessionSummary = {
      ...summary("__proto__", "desktop", 905, "running", { revision: 3 }),
      access: "read",
    }
    const afterGuest = updatesReceived(base, { sessions: [protoGuest] })
    expect(Object.hasOwn(afterGuest.guests, "__proto__")).toBe(true)
    expect(Object.getPrototypeOf(afterGuest.guests)).toBe(Object.prototype)
    expect(sessionOf(afterGuest, "__proto__")).toBe(protoGuest)
  })
})
