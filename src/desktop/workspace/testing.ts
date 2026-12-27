import { companionKey, withCompanion } from "./model/companion"
import { agentForCatalogProvider, agentChoice } from "../../onboarding/model/onboarding"
/**
 * What the workspace's tests share: a small index, a source whose
 * every answer the test decides — success, a typed refusal, or silence until
 * released — a real desktop store around it, and animation frames a test
 * runs itself. Only tests import this.
 */
import { conversationTitle } from "@nessa/client/internal"
import { makeDesktopStore } from "../store"
import type {
  OutgoingMessage,
  RememberedFilter,
  WorkspaceSource,
  WorkspaceUpdate,
} from "./application/ports"
import { defaultFilter, type AgentsFilter } from "./model/overview/filter"
import type { FailureDiagnostic, WorkspaceFailureReason } from "./model/failure"
import type { PaneRoom } from "../split-panes/model/pane-sizing"
import {
  type ArtifactSource,
  type TerminalSource,
  WorkspaceSourceError,
  WorkspaceModelError,
} from "./application/ports"
import { createQuestionFlights } from "./application/question-flights"
import type {
  WorkspaceIndex,
  SessionStatus,
  SessionSummary,
} from "./model/workspace-index"
import type { Transcript } from "./model/transcript"
import type { ArtifactKey } from "./model/artifacts"
import { parseQualifiedId } from "./model/gateway-id"
import { atWork, emptyTranscript } from "./model/transcript"
import { panesOf, type Pane, type PaneLayout } from "../split-panes/model/pane-layout"
import { paneItemOf } from "./model/pane-item"
import { loadWorkspace } from "./adapters/store/commands"
import { fixtureCatalog } from "./adapters/in-memory/fixture-catalog"
import sampleIssuesDashboard from "./adapters/in-memory/sample-issues.dashboard.json?raw"
import { workspaceActions } from "./adapters/store/slice"
import { initialWorkspace, type WorkspaceState } from "./application/workspace-state"
import { LOCAL_GATEWAY_ID } from "./model/gateway-id"

/**
 * What a pane shows, as a test reads it: a session's id, or a widget as
 * `widget <plugin>/<id>` — read through the one codec, as every reader is.
 */
export { sampleIssuesDashboard }

export function artifactIn(sessionId: string, artifactId: string): ArtifactKey {
  return { gatewayId: parseQualifiedId(sessionId).gatewayId, artifactId, sessionId }
}

export function shownBy(pane: Pane): string {
  const item = paneItemOf(pane.item)
  if (!item) throw new Error(`a pane holds a key the codec did not write: ${pane.item}`)
  if (item.kind === "session") return item.sessionId
  if (item.kind === "terminal") return `terminal ${item.terminalId}`
  if (item.kind === "app") return `app ${item.app.appId}/${item.app.view}`
  if (item.kind === "page") return `page ${item.pageId}`
  return `widget ${item.widget.plugin}/${item.widget.id}`
}

/** What the panes show, in reading order. */
export function shownIn(panes: PaneLayout | null): string[] {
  return panes ? panesOf(panes).map(shownBy) : []
}

export const opus = { provider: "anthropic", modelId: "claude-opus-5" } as const
export const astra = { provider: "openai", modelId: "gpt-6-astra" } as const

export function summary(
  id: string,
  channelId: string,
  updatedAt: number,
  status: SessionStatus = "idle",
  extra: Partial<SessionSummary> = {},
): SessionSummary {
  return {
    id,
    channelId,
    title: `Session ${id}`,
    model: opus,
    status,
    startedAt: updatedAt - 10,
    updatedAt,
    preview: `Preview of ${id}`,
    pinned: false,
    unread: false,
    revision: 1,
    ...extra,
  }
}

/**
 * Two sections; `desktop` holds three sessions (one waiting, one running),
 * `gateway` one, `empty` none.
 */
export function testIndex(): WorkspaceIndex {
  return {
    sections: [
      { id: "starred", name: "Starred" },
      { id: "labs", name: "Labs" },
    ],
    channels: [
      { id: "desktop", name: "desktop", sectionId: "starred", private: false, topic: "" },
      { id: "empty", name: "empty", sectionId: "starred", private: false, topic: "" },
      { id: "gateway", name: "gateway", sectionId: "labs", private: true, topic: "" },
    ],
    sessions: [
      summary("a", "desktop", 300, "running"),
      summary("b", "desktop", 200, "needs-you", { unread: true }),
      summary("c", "desktop", 100),
      summary("d", "gateway", 400, "idle", { model: astra, pinned: true }),
    ],
  }
}

type Method = Exclude<keyof WorkspaceSource, "subscribe">

export interface FakeSource extends WorkspaceSource {
  /** Every call, in order, as `[method, ...arguments]`. */
  readonly calls: unknown[][]
  /** Makes a method refuse with this reason until cleared with `undefined`. */
  refuse(
    method: Method,
    reason: WorkspaceFailureReason | undefined,
    diagnostic?: FailureDiagnostic,
  ): void
  eraseChat(sessionId: string): void
  /** Holds a method's answers until `release` is called. */
  hold(method: Method): void
  release(method: Method): Promise<void>
  /** Tells subscribers of an update, and keeps any summary it carries as current. */
  emit(update: WorkspaceUpdate): void
  transcripts: Map<string, Transcript>
}

export function fakeSource(index: WorkspaceIndex = testIndex()): FakeSource {
  const listeners = new Set<(update: WorkspaceUpdate) => void>()
  const refusals = new Map<Method, WorkspaceFailureReason>()
  const diagnostics = new Map<Method, FailureDiagnostic>()
  const held = new Map<Method, (() => void)[] | null>()
  const calls: unknown[][] = []
  // The summaries as the source last said them, so pin and archive report the next revision.
  const archived = new Set<string>()
  const deleted = new Set<string>()
  const summaries = new Map(index.sessions.map((session) => [session.id, session]))
  const emit = (update: WorkspaceUpdate) => {
    if (update.kind === "session") {
      // Listed again by the source itself: it holds the session once more.
      summaries.set(update.session.id, update.session)
      archived.delete(update.session.id)
    }
    if (
      update.kind === "transcript" &&
      update.transcript.revision >
        (transcripts.get(update.transcript.sessionId)?.revision ?? 0)
    )
      transcripts.set(update.transcript.sessionId, update.transcript)
    if (update.kind === "session-removed") {
      summaries.delete(update.sessionId)
      archived.add(update.sessionId)
    }
    listeners.forEach((listener) => listener(update))
  }
  const transcripts = new Map<string, Transcript>(
    index.sessions.map((session) => [
      session.id,
      // The source counts from 1; revision 0 is the window's own.
      { ...emptyTranscript(session.id), revision: 1 },
    ]),
  )

  // An approval answered: the conversation no longer asks it, one revision on.
  function answered(sessionId: string, approvalId: string) {
    if (archived.has(sessionId) || !summaries.has(sessionId))
      throw new WorkspaceSourceError("unknown-session")
    const transcript = transcripts.get(sessionId)
    if (!transcript?.approvals.some((approval) => approval.id === approvalId))
      throw new WorkspaceSourceError("not-waiting")
    const next = {
      ...transcript,
      approvals: transcript.approvals.filter((approval) => approval.id !== approvalId),
      revision: transcript.revision + 1,
    }
    transcripts.set(sessionId, next)
    emit({ kind: "transcript", transcript: next })
  }

  function answer<T>(method: Method, args: unknown[], value: () => T): Promise<T> {
    calls.push([method, ...args])
    const settle = () => {
      const reason = refusals.get(method)
      if (reason)
        throw new WorkspaceSourceError(reason, undefined, diagnostics.get(method))
      return value()
    }
    const waiting = held.get(method)
    if (!waiting) return Promise.resolve().then(settle)
    return new Promise<void>((resolve) => waiting.push(resolve)).then(settle)
  }

  return {
    calls,
    transcripts,
    refuse: (method, reason, diagnostic) => {
      if (reason) refusals.set(method, reason)
      else refusals.delete(method)
      if (reason && diagnostic) diagnostics.set(method, diagnostic)
      else diagnostics.delete(method)
    },
    hold: (method) => held.set(method, []),
    release: async (method) => {
      const waiting = held.get(method) ?? []
      held.delete(method)
      for (const resolve of waiting) resolve()
      await Promise.resolve()
    },
    emit,
    index: () => answer("index", [], () => index),
    chatFate: (sessionId) =>
      answer("chatFate", [sessionId], () =>
        deleted.has(sessionId)
          ? "deleted"
          : summaries.has(sessionId) || archived.has(sessionId)
            ? "kept"
            : "missing",
      ),
    eraseChat: (sessionId) => {
      deleted.add(sessionId)
      emit({
        kind: "session-removed",
        sessionId,
        revision: (summaries.get(sessionId)?.revision ?? 0) + 1,
      })
    },
    transcript: (sessionId, freshness) =>
      answer("transcript", [sessionId], () => {
        if (archived.has(sessionId)) throw new WorkspaceSourceError("unknown-session")
        const transcript = transcripts.get(sessionId)
        if (!transcript) throw new WorkspaceSourceError("unknown-session")
        const model = summaries.get(sessionId)?.model
        if (freshness === "fresh" && model) {
          const snapshot = {
            ...transcript,
            revision: transcript.revision + 1,
            model,
            agent: agentForCatalogProvider(model.provider),
          }
          transcripts.set(sessionId, snapshot)
          return snapshot
        }
        return transcript
      }),
    subscribe(listener) {
      listeners.add(listener)
      listener({ kind: "catalog", gatewayId: LOCAL_GATEWAY_ID, catalog: fixtureCatalog })
      return () => listeners.delete(listener)
    },
    startFresh: (sessionId) => answer("startFresh", [sessionId], () => true),
    send: (message: OutgoingMessage) =>
      answer("send", [message], () => {
        // As the port says: a session it does not hold is begun only by a start,
        // and never under an archived id.
        if (
          archived.has(message.sessionId) ||
          (!summaries.has(message.sessionId) && !message.start)
        )
          throw new WorkspaceSourceError("unknown-session")
        message.onProfileBindingResult?.(true)
      }),
    // Like any source: the conversation that no longer asks reaches subscribers first.
    approve: (sessionId, approvalId, scope, initiator, optionId) =>
      answer("approve", [sessionId, approvalId, scope, initiator, optionId], () =>
        answered(sessionId, approvalId),
      ),
    deny: (sessionId, approvalId, initiator, optionId) =>
      answer("deny", [sessionId, approvalId, initiator, optionId], () =>
        answered(sessionId, approvalId),
      ),
    retryReview: (sessionId, approvalId) => {
      calls.push(["retryReview", sessionId, approvalId])
    },
    answerQuestion: (sessionId, executionId, questionId, choices, initiator) =>
      answer(
        "answerQuestion",
        [sessionId, executionId, questionId, choices, initiator],
        () => {
          if (archived.has(sessionId) || !summaries.has(sessionId))
            throw new WorkspaceSourceError("unknown-session")
          const transcript = transcripts.get(sessionId)
          const asked = transcript?.questions?.some(
            (question) =>
              question.executionId === executionId && question.questionId === questionId,
          )
          if (!transcript || !asked) throw new WorkspaceSourceError("not-waiting")
          const next = {
            ...transcript,
            questions: (transcript.questions ?? []).filter(
              (question) =>
                question.executionId !== executionId ||
                question.questionId !== questionId,
            ),
            revision: transcript.revision + 1,
          }
          transcripts.set(sessionId, next)
          emit({ kind: "transcript", transcript: next })
        },
      ),
    // Like any source: the conversation that no longer runs reaches subscribers first.
    stop: (sessionId, initiator) =>
      answer("stop", [sessionId, initiator], () => {
        if (archived.has(sessionId) || !summaries.has(sessionId))
          throw new WorkspaceSourceError("unknown-session")
        const transcript = transcripts.get(sessionId)
        if (!transcript || !atWork(transcript))
          throw new WorkspaceSourceError("not-waiting")
        const next: Transcript = {
          ...transcript,
          activity: null,
          approvals: [],
          questions: [],
          messages: transcript.messages.map((message) => {
            if (!("working" in message) || !message.working) return message
            const { working: _working, ...settled } = message
            return settled
          }),
          revision: transcript.revision + 1,
        }
        transcripts.set(sessionId, next)
        emit({ kind: "transcript", transcript: next })
      }),
    // Like any source: the conversation saying the new access reaches subscribers first.
    setModel: (sessionId, selection, attempt, initiator) =>
      answer("setModel", [sessionId, selection, attempt, initiator], () => {
        const { requestId } = attempt
        const model = {
          provider:
            agentChoice(selection.agent)?.description.catalogProvider ?? selection.agent,
          modelId: selection.modelId,
        }
        const old = summaries.get(sessionId)
        if (!old) throw new WorkspaceSourceError("unknown-session")
        const session = { ...old, model, revision: old.revision + 1 }
        summaries.set(sessionId, session)
        emit({ kind: "session", session })
        return {
          requestId,
          model: model.modelId,
          approvalMode: "ask" as const,
          effect: "nextTurn" as const,
        }
      }).catch((error) => {
        if (error instanceof WorkspaceSourceError)
          throw new WorkspaceModelError(error.reason, false, error.diagnostic)
        throw error
      }),
    setUsageLimitAutoContinue: (enabled, initiator) =>
      answer("setUsageLimitAutoContinue", [enabled, initiator], () => {
        for (const [sessionId, transcript] of transcripts) {
          const next: Transcript = {
            ...transcript,
            usageLimitAutoContinue: enabled,
            revision: transcript.revision + 1,
          }
          transcripts.set(sessionId, next)
          emit({ kind: "transcript", transcript: next })
        }
      }),
    setAccess: (sessionId, mode, initiator) =>
      answer("setAccess", [sessionId, mode, initiator], () => {
        if (archived.has(sessionId) || !summaries.has(sessionId))
          throw new WorkspaceSourceError("unknown-session")
        const transcript = transcripts.get(sessionId) ?? {
          ...emptyTranscript(sessionId),
          revision: 1,
        }
        const next: Transcript = {
          ...transcript,
          access: { mode, modes: ["ask", "auto", "full"] },
          revision: transcript.revision + 1,
        }
        transcripts.set(sessionId, next)
        emit({ kind: "transcript", transcript: next })
      }),
    // Like any source: the change reaches subscribers before the call resolves.
    setPinned: (sessionId, pinned, initiator) =>
      answer("setPinned", [sessionId, pinned, initiator], () => {
        const session = summaries.get(sessionId)
        if (!session) throw new WorkspaceSourceError("unknown-session")
        emit({
          kind: "session",
          session: { ...session, pinned, revision: session.revision + 1 },
        })
      }),
    setCompanion: (sessionId, companion, initiator) =>
      answer("setCompanion", [sessionId, companion, initiator], () => {
        const transcript = transcripts.get(sessionId)
        if (!transcript) throw new WorkspaceSourceError("unknown-session")
        const next = {
          ...transcript,
          companions: withCompanion(transcript.companions, companion),
          revision: transcript.revision + 1,
        }
        transcripts.set(sessionId, next)
        emit({ kind: "transcript", transcript: next })
      }),
    removeCompanion: (sessionId, companion, initiator) =>
      answer("removeCompanion", [sessionId, companion, initiator], () => {
        const transcript = transcripts.get(sessionId)
        if (!transcript) throw new WorkspaceSourceError("unknown-session")
        const gone = companionKey(companion)
        const next = {
          ...transcript,
          companions: transcript.companions?.filter(
            (each) =>
              companionKey(each) !== gone ||
              (companion.at !== undefined && each.at !== companion.at),
          ),
          revision: transcript.revision + 1,
        }
        transcripts.set(sessionId, next)
        emit({ kind: "transcript", transcript: next })
      }),
    archive: (sessionId, initiator) =>
      answer("archive", [sessionId, initiator], () => {
        const session = summaries.get(sessionId)
        if (!session) throw new WorkspaceSourceError("unknown-session")
        emit({ kind: "session-removed", sessionId, revision: session.revision + 1 })
      }),
    rename: (sessionId, typed, initiator) =>
      answer("rename", [sessionId, typed, initiator], () => {
        const session = summaries.get(sessionId)
        if (!session) throw new WorkspaceSourceError("unknown-session")
        const title = conversationTitle(typed) ?? session.title
        emit({
          kind: "session",
          session: { ...session, title, revision: session.revision + 1 },
        })
      }),
    fork: (sessionId, initiator) =>
      answer("fork", [sessionId, initiator], () => {
        const session = summaries.get(sessionId)
        if (!session) throw new WorkspaceSourceError("unknown-session")
        const forked = `${sessionId}-fork`
        emit({ kind: "session", session: { ...session, id: forked, revision: 1 } })
        return forked
      }),
    delete: (sessionId, initiator) =>
      answer("delete", [sessionId, initiator], () => {
        const session = summaries.get(sessionId)
        if (!session) throw new WorkspaceSourceError("unknown-session")
        emit({ kind: "session-removed", sessionId, revision: session.revision + 1 })
      }),
    markRead: (sessionId) => answer("markRead", [sessionId], () => undefined),
    keepFollowing: (sessionId) => void calls.push(["keepFollowing", sessionId]),
  }
}

/** The overview's filter kept in memory, as storage would keep it between launches. */
export function keptFilter(
  initial: AgentsFilter = defaultFilter,
): RememberedFilter & { readonly writes: AgentsFilter[] } {
  const writes: AgentsFilter[] = []
  return {
    writes,
    read: () => writes.at(-1) ?? initial,
    write: (filter) => void writes.push(filter),
  }
}

/** A grid with room for three columns of two panes, and a sidebar that could fold. */
export const roomyGrid: PaneRoom = { width: 1100, height: 800, spare: 256 }

/**
 * A desktop store over `source`, with a clock at 1000, ids counting up, and
 * the panes' room as `measure` says — a roomy grid unless a test says
 * otherwise.
 */
export function testStore(
  source: WorkspaceSource = fakeSource(),
  measure: () => PaneRoom | undefined = () => roomyGrid,
  overviewFilter: RememberedFilter = keptFilter(),
  artifacts?: ArtifactSource,
  terminals?: TerminalSource,
) {
  let next = 0
  const store = makeDesktopStore({
    workspace: source,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure,
    overviewFilter,
    questionFlights: createQuestionFlights(),
    ...(artifacts ? { artifacts } : {}),
    ...(terminals ? { terminals } : {}),
  })
  listCatalog(store)
  return store
}

export function listCatalog(store: ReturnType<typeof makeDesktopStore>): void {
  store.dispatch(
    workspaceActions.catalogListed({
      gatewayId: LOCAL_GATEWAY_ID,
      catalog: fixtureCatalog,
    }),
  )
}

export const listedWorkspace: WorkspaceState = {
  ...initialWorkspace,
  catalogs: { [LOCAL_GATEWAY_ID]: fixtureCatalog },
}

/** Lets every settled promise run its continuations. */
export async function settle(times = 5): Promise<void> {
  for (let index = 0; index < times; index++) await Promise.resolve()
}

/** The index loaded, which is where a command test starts. */
export async function ready(source = fakeSource()) {
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  await settle()
  return { store, source }
}

/** What the panes show, as a list of session ids. */
export const shown = (store: ReturnType<typeof testStore>) =>
  shownIn(store.getState().workspace.panes)

/** A session's outbox, or none. */
export const outboxOf = (store: ReturnType<typeof testStore>, sessionId: string) =>
  store.getState().workspace.outbox[sessionId] ?? []

/**
 * Animation frames a test runs itself.
 *
 * jsdom fires `requestAnimationFrame` from a `setInterval` of one frame, and
 * a callback that asks for the next frame waits out another interval counted
 * from when the first returned. A wall-clock wait started beside that chain
 * can end between the two when the event loop is busy, so a caret that lands
 * on the second frame is not there yet — and a frame left queued by an
 * earlier test can still land in the next one. Installed, a frame runs only
 * when `runFrame` says so.
 */
export function controlledAnimationFrames(): {
  pending: () => number
  /** Runs the callbacks queued now, not the frame they themselves ask for. */
  runFrame: () => void
  restore: () => void
  /** Where each callback still queued was asked for. Empty once it has run. */
  pendingStacks: () => readonly string[]
} {
  const queued = new Map<number, FrameRequestCallback>()
  const stacks = new Map<number, string>()
  let next = 1
  const request = window.requestAnimationFrame
  const cancel = window.cancelAnimationFrame
  window.requestAnimationFrame = (callback) => {
    const id = next++
    queued.set(id, callback)
    stacks.set(id, new Error("animation frame").stack ?? "")
    return id
  }
  window.cancelAnimationFrame = (id) => {
    queued.delete(id)
    stacks.delete(id)
  }
  return {
    pending: () => queued.size,
    pendingStacks: () => [...stacks.values()],
    runFrame() {
      // A callback can cancel one queued beside it; that one does not run.
      for (const id of [...queued.keys()]) {
        const callback = queued.get(id)
        if (callback === undefined) continue
        queued.delete(id)
        stacks.delete(id)
        callback(performance.now())
      }
    },
    restore() {
      queued.clear()
      stacks.clear()
      window.requestAnimationFrame = request
      window.cancelAnimationFrame = cancel
    },
  }
}

export type AnimationFrames = ReturnType<typeof controlledAnimationFrames>

/**
 * Runs up to `count` frames already asked for, and the frames those ask for,
 * each inside `act`. Eight covers the caret's chain (`settle`, then
 * `focusInFront`) with the same room the old wall-clock wait had, and stops
 * short of a frame that reschedules itself for as long as something is open.
 */
export async function flushAnimationFrames(
  frames: AnimationFrames,
  act: (callback: () => void) => unknown,
  count = 8,
): Promise<void> {
  for (let step = 0; step < count && frames.pending() > 0; step++)
    await act(() => frames.runFrame())
}
