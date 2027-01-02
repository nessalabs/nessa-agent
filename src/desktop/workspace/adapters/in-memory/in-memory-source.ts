import { askedDecision, expectedAnswer, textContent } from "../../../../conversation"
import { companionKey, withCompanion } from "../../model/companion"
import { conversationTitle } from "@nessa/client/internal"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import type { ChannelChange } from "./in-memory-channels"
import { fixtureCatalog } from "./fixture-catalog"
import { catalogModels } from "../../../model/model-catalog"
import { agentForProvider } from "../../../model/composer-options"
import type { Channel, SessionSummary } from "../../model/workspace-index"
import type { Decision } from "../../model/decisions"
import {
  atWork,
  emptyTranscript,
  type Approval,
  type ApprovalChoice,
  type Message,
  type MessageApp,
  type Part,
  type QuestionChoice,
  type Transcript,
  type TranscriptQuestion,
  type TurnMessage,
} from "../../model/transcript"
import {
  failureReason,
  WorkspaceSourceError,
  WorkspaceModelError,
  type ApprovalScope,
  type Initiator,
  type OutgoingMessage,
  type WorkspaceSource,
  type WorkspaceUpdate,
} from "../../application/ports"
import type { WorkspaceFailureReason } from "../../model/failure"
import type { AccessMode } from "../../model/access"
import { acceptedQuestionChoices } from "./question-answer"
import { sampleProfiles, sampleWorkspace } from "./sample-workspace"
import {
  approvedReply,
  deniedReply,
  replyTo,
  runningNow,
  scriptTiming,
} from "./scripted-replies"

export interface Schedule {
  now(): number
  after(ms: number, run: () => void): () => void
}

export interface AuditedState {
  readonly revision: number
  readonly pinned: boolean
  readonly waitingOn: { readonly approvalId: string; readonly command: string } | null
  readonly turn: string | null
  readonly access: AccessMode | null
}

export interface AuditEntry {
  readonly sessionId: string
  readonly action:
    | "allow-once"
    | "allow-always"
    | "deny"
    | "pin"
    | "unpin"
    | "press-timer"
    | "set-companion"
    | "remove-companion"
    | "archive"
    | "rename"
    | "fork"
    | "start-side-chat"
    | "delete"
    | "let-go"
    | "answer-question"
    | "decline-question"
    | "stop"
    | "set-access"
    | "usage-limit-auto-continue"
  readonly approvalId?: string
  readonly questionId?: string
  readonly executionId?: string
  readonly question?: TranscriptQuestion
  readonly choices?: readonly QuestionChoice[]
  readonly access?: AccessMode
  readonly title?: string
  readonly messageId?: string
  readonly initiator: Initiator
  readonly at: number
  readonly before?: AuditedState | null
  readonly outcome: "asked" | "taken" | { readonly refused: WorkspaceFailureReason }
  readonly after?: number
  readonly settledAt?: number
}

export interface InMemorySource
  extends
    Omit<WorkspaceSource, "setPinned">,
    Required<Pick<WorkspaceSource, "setPinned">> {
  appMessage(sessionId: string, app: MessageApp, text: string): Promise<void>
  audit(): readonly AuditEntry[]
  dispose(): void
  addChannel(channel: Omit<Channel, "sectionId">): Channel
  changeChannel(channelId: string, next: ChannelChange): Channel | undefined
  ownerDecisions(sessionId: string): readonly Decision[]
  onFollowUp(listener: (askId: string) => void): void
  onAnswered(listener: (asked: string) => void): void
}

export function inMemorySource(
  schedule: Schedule,
  seed: ReturnType<typeof sampleWorkspace> = sampleWorkspace(schedule.now()),
): InMemorySource {
  const archived = new Set<string>()
  const deleted = new Set<string>()
  const sessions = new Map(seed.index.sessions.map((session) => [session.id, session]))
  const answered = new Map<string, Decision[]>()
  const followUps = new Set<(askId: string) => void>()
  const answers = new Set<(asked: string) => void>()
  const transcripts = new Map(seed.transcripts)
  let channels: readonly Channel[] = seed.index.channels
  const listeners = new Set<(update: WorkspaceUpdate) => void>()
  const scripts = new Map<string, Set<() => void>>()
  let disposed = false
  const guard = () => {
    if (disposed) throw new WorkspaceSourceError("unavailable")
  }
  const live = <T>(work: () => T): Promise<T> =>
    run(() => {
      guard()
      return work()
    })
  let entries: readonly AuditEntry[] = Object.freeze([])
  const stateOf = (sessionId: string): AuditedState | null => {
    const held = sessions.get(sessionId)
    if (!held) return null
    const transcript = transcripts.get(sessionId)
    const approval = transcript?.approvals[0]
    return Object.freeze({
      revision: held.revision,
      pinned: held.pinned,
      waitingOn: approval
        ? Object.freeze({ approvalId: approval.id, command: approval.command })
        : null,
      turn: atWork(transcript)
        ? ([...(transcript?.messages ?? [])]
            .reverse()
            .find((message) => message.role === "user")?.id ?? null)
        : null,
      access: transcript?.access?.mode ?? null,
    })
  }
  const audited = (
    asked: Pick<
      AuditEntry,
      | "sessionId"
      | "action"
      | "approvalId"
      | "questionId"
      | "executionId"
      | "access"
      | "title"
      | "initiator"
    >,
    work: (record: (change: Partial<AuditEntry>) => void) => number,
  ): Promise<void> => {
    let entry: AuditEntry | undefined
    const replace = (change: Partial<AuditEntry>) => {
      if (!entry) throw new Error("an audit entry is replaced only after it is opened")
      const next: AuditEntry = Object.freeze({ ...entry, ...change })
      entries = Object.freeze(entries.map((each) => (each === entry ? next : each)))
      entry = next
    }
    return run(() => {
      const opened: AuditEntry = Object.freeze({
        ...asked,
        at: schedule.now(),
        outcome: "asked",
      })
      entry = opened
      entries = Object.freeze([...entries, opened])
      guard()
      replace({ before: stateOf(asked.sessionId) })
      return work(replace)
    }).then(
      (after) => replace({ outcome: "taken", after, settledAt: schedule.now() }),
      (error: unknown) => {
        replace({ outcome: { refused: failureReason(error) }, settledAt: schedule.now() })
        throw error
      },
    )
  }

  const tell = (listener: (update: WorkspaceUpdate) => void, update: WorkspaceUpdate) => {
    try {
      listener(update)
    } catch (error) {
      console.error("A workspace listener failed", error)
    }
  }
  const emit = (update: WorkspaceUpdate) => {
    if (disposed) return
    for (const listener of listeners) tell(listener, update)
  }

  const known = (sessionId: string): SessionSummary => {
    const session = sessions.get(sessionId)
    if (!session) throw new WorkspaceSourceError("unknown-session")
    return session
  }

  const erase = (sessionId: string): number => {
    const revision = known(sessionId).revision + 1
    stopScript(sessionId)
    sessions.delete(sessionId)
    transcripts.delete(sessionId)
    archived.add(sessionId)
    deleted.add(sessionId)
    emit({ kind: "session-removed", sessionId, revision })
    return revision
  }

  const sideChatsOf = (sessionId: string) =>
    [...sessions.values()].filter(({ sideOf }) => sideOf === sessionId)
  const closeSideChats = (sessionId: string) => {
    for (const side of sideChatsOf(sessionId)) erase(side.id)
  }

  const putSession = (change: SessionSummary): SessionSummary => {
    const { running: _was, ...rest } = change
    const session: SessionSummary = {
      ...rest,
      ...(change.status === "running" ? { running: true as const } : {}),
      revision: (sessions.get(change.id)?.revision ?? 0) + 1,
    }
    sessions.set(session.id, session)
    emit({ kind: "session", session })
    return session
  }

  const putTranscript = (change: Transcript): Transcript => {
    const transcript = {
      ...change,
      revision: transcriptOf(change.sessionId).revision + 1,
    }
    transcripts.set(transcript.sessionId, transcript)
    emit({ kind: "transcript", transcript })
    const session = sessions.get(transcript.sessionId)
    const asked = transcript.questions ?? []
    const listed = session?.questions ?? []
    if (
      session &&
      (asked.length !== listed.length ||
        asked.some((question, at) => question.key !== listed[at]?.key))
    ) {
      const { questions: _questions, ...rest } = session
      putSession({ ...rest, ...(asked.length ? { questions: asked } : {}) })
    }
    return transcript
  }

  const transcriptOf = (sessionId: string): Transcript =>
    transcripts.get(sessionId) ?? { ...emptyTranscript(sessionId), revision: 1 }

  const stopScript = (sessionId: string) => {
    for (const cancel of scripts.get(sessionId) ?? []) cancel()
    scripts.delete(sessionId)
    const current = transcriptOf(sessionId)
    const writing = (message: Message) => "working" in message && message.working
    if (current.messages.some(writing))
      putTranscript({
        ...current,
        messages: current.messages.map((message) => {
          if (!writing(message)) return message
          const { working: _working, ...settled } = message as TurnMessage
          return settled
        }),
      })
  }

  const later = (sessionId: string, ms: number, run: () => void) => {
    const timers = scripts.get(sessionId) ?? new Set<() => void>()
    scripts.set(sessionId, timers)
    const cancel = schedule.after(ms, () => {
      timers.delete(cancel)
      run()
    })
    timers.add(cancel)
  }

  const agentMessage = (sessionId: string, parts: readonly Part[]): TurnMessage => ({
    id: `${sessionId}-${transcriptOf(sessionId).messages.length + 1}`,
    role: "agent",
    at: schedule.now(),
    parts,
  })

  const settle = (sessionId: string, preview: string) => {
    putSession({
      ...known(sessionId),
      status: "idle",
      preview,
      now: undefined,
      updatedAt: schedule.now(),
    })
    stopScript(sessionId)
  }

  const sayNow = (sessionId: string, now: string) => {
    const session = known(sessionId)
    if (session.now !== now) putSession({ ...session, now })
  }

  const stream = (
    sessionId: string,
    steps: readonly Part[],
    reply: string,
    now: string,
    asked: string,
  ) => {
    const words = reply.split(/(?<=\s)/)
    const message: TurnMessage = {
      ...agentMessage(sessionId, [...steps, { kind: "text", text: "" }]),
      working: true,
    }
    const base = transcriptOf(sessionId)
    const write = (shown: number) => {
      const current = transcriptOf(sessionId)
      const { working: _working, ...settled } = message
      const written: Message = {
        ...(shown === words.length ? settled : message),
        parts: [...steps, { kind: "text", text: words.slice(0, shown).join("") }],
      }
      const others = current.messages.filter((other) => other.id !== message.id)
      putTranscript({ ...current, activity: null, messages: [...others, written] })
    }
    putTranscript({ ...base, activity: null, messages: [...base.messages, message] })
    sayNow(sessionId, now)
    const last = [...steps].reverse().find((part) => part.kind === "step")
    if (last?.kind === "step") previewStep(sessionId, last.label)
    const step = (shown: number) => {
      const next = Math.min(shown + scriptTiming.wordsPerStep, words.length)
      write(next)
      if (next === words.length) {
        for (const listener of answers) listener(asked)
        settle(sessionId, reply)
      } else later(sessionId, scriptTiming.stepMs, () => step(next))
    }
    later(sessionId, scriptTiming.stepMs, () => step(0))
  }

  const previewStep = (sessionId: string, step: string) => {
    const session = known(sessionId)
    if (session.preview !== step) putSession({ ...session, preview: step })
  }

  const setActivity = (sessionId: string, label: string, now: string) => {
    putTranscript({
      ...transcriptOf(sessionId),
      activity: { label, since: schedule.now() },
    })
    previewStep(sessionId, label)
    sayNow(sessionId, now)
  }

  const channelName = (sessionId: string, starting?: string) =>
    channels.find(
      (channel) => channel.id === (sessions.get(sessionId)?.channelId ?? starting),
    )?.name ?? ""

  const profileBindings = new Map<string, string>()

  const accept = (message: OutgoingMessage, app?: MessageApp) => {
    const at = schedule.now()
    const existing = sessions.get(message.sessionId)
    if ((!existing && !message.start) || archived.has(message.sessionId))
      throw new WorkspaceSourceError("unknown-session")
    if (
      transcriptOf(message.sessionId).messages.some(
        (held) => held.id === message.messageId,
      )
    )
      return
    if (
      message.expectedAskId !== undefined &&
      message.expectedAskId !== existing?.ask?.askId
    )
      throw new WorkspaceSourceError("not-waiting", undefined, {
        code: "stale_permission",
        message: "This question is no longer waiting.",
      })
    const found = stateOf(message.sessionId)
    const answers =
      existing?.ask && message.followUpOf === undefined
        ? expectedAnswer(askedDecision(existing.ask), textContent(message.text), [])
        : undefined
    const reply = replyTo(
      message.text,
      channelName(message.sessionId, message.start?.channelId),
    )
    if (existing?.ask && message.followUpOf === undefined) {
      const ask = existing.ask
      const text = message.text.trim()
      const choice = answers?.picked
      answered.set(message.sessionId, [
        {
          ask,
          askedAtMs: existing.updatedAt,
          outcome: message.returnsAsk
            ? { state: "returned", reason: text, settledBy: "pill", atMs: at }
            : {
                state: "decided",
                settledBy: message.expectedAskId === undefined ? "session" : "pill",
                text,
                ...(choice === undefined ? {} : { choice }),
                atMs: at,
              },
        },
        ...(answered.get(message.sessionId) ?? []),
      ])
    }
    const session: SessionSummary = existing
      ? {
          ...(message.followUpOf === undefined ? unasked(existing) : existing),
          status: "running",
          preview: message.text,
          now: reply.now.thinking,
          updatedAt: at,
          model: message.model,
        }
      : {
          id: message.sessionId,
          channelId: message.start?.channelId ?? "",
          title: message.start?.title ?? message.text,
          model: message.model,
          status: "running",
          startedAt: at,
          updatedAt: at,
          preview: message.text,
          now: reply.now.thinking,
          pinned: false,
          unread: false,
          revision: 0,
        }
    stopScript(session.id)
    putSession(session)
    if (message.followUpOf !== undefined)
      for (const listener of followUps) listener(message.followUpOf)
    const transcript = transcriptOf(session.id)
    const written: Message = {
      id: message.messageId,
      role: "user",
      at,
      parts: [{ kind: "text", text: message.text }],
      ...(app ? { app } : {}),
      ...(answers && !message.returnsAsk ? { answered: answers } : {}),
    }
    if (found?.waitingOn)
      entries = Object.freeze([
        ...entries,
        Object.freeze({
          sessionId: session.id,
          action: "let-go",
          approvalId: found.waitingOn.approvalId,
          messageId: message.messageId,
          initiator: message.initiator,
          at,
          before: found,
          outcome: "taken",
          after: sessions.get(session.id)?.revision,
          settledAt: schedule.now(),
        } satisfies AuditEntry),
      ])
    putTranscript({
      ...transcript,
      messages: [
        ...transcript.messages.filter((other) => other.id !== written.id),
        written,
      ],
      approvals: [],
      activity: { label: "Thinking", since: at },
      ...(!existing && message.start?.access
        ? { access: { mode: message.start.access, modes: ["ask", "auto", "full"] } }
        : {}),
    })
    later(session.id, scriptTiming.readingMs, () =>
      setActivity(session.id, "Reading the workspace", reply.now.reading),
    )
    later(session.id, scriptTiming.answerMs, () =>
      stream(session.id, reply.steps, reply.text, reply.now.writing, message.text),
    )
  }

  const waiting = (sessionId: string, approvalId: string) => {
    known(sessionId)
    const transcript = transcriptOf(sessionId)
    const approval = transcript.approvals.find((asked) => asked.id === approvalId)
    if (!approval) throw new WorkspaceSourceError("not-waiting")
    return { transcript, approval }
  }

  const waitingQuestion = (
    sessionId: string,
    executionId: string,
    questionId: string,
  ) => {
    known(sessionId)
    const transcript = transcriptOf(sessionId)
    const asked = transcript.questions?.some(
      (question) =>
        question.executionId === executionId && question.questionId === questionId,
    )
    if (!asked) throw new WorkspaceSourceError("not-waiting")
    return transcript
  }

  const offered = (approval: Approval, choice: ApprovalChoice, optionId: string) => {
    const option = approval.options.find((each) => each.id === optionId)
    if (!option || option.choice !== choice)
      throw new WorkspaceSourceError("not-supported")
  }

  const ownerDecisions = (sessionId: string): readonly Decision[] => {
    const ask = sessions.get(sessionId)?.ask
    const waiting: Decision[] = ask
      ? [
          {
            ask,
            askedAtMs: sessions.get(sessionId)?.updatedAt ?? 0,
            outcome: { state: "waiting" },
          },
        ]
      : []
    return [...waiting, ...(answered.get(sessionId) ?? [])]
  }

  return {
    ownerDecisions,
    onFollowUp: (listener) => void followUps.add(listener),
    onAnswered: (listener) => void answers.add(listener),
    addChannel: (made) => {
      const held = channels.find((channel) => channel.id === made.id)
      if (held) return held
      const channel = { ...made, sectionId: seed.index.sections[0]?.id ?? "" }
      channels = [...channels, channel]
      return channel
    },
    changeChannel: (channelId, next) => {
      const held = channels.find((channel) => channel.id === channelId)
      const change = held && next(held)
      if (!held || !change) return undefined
      const kept = { ...held, ...change }
      channels = channels.map((channel) => (channel === held ? kept : channel))
      return kept
    },
    index: () =>
      live(() => ({
        sections: seed.index.sections,
        channels,
        sessions: [...sessions.values()].filter(({ sideOf }) => sideOf === undefined),
      })),
    transcript: (sessionId) =>
      live(() => {
        known(sessionId)
        return transcriptOf(sessionId)
      }),
    subscribe(listener) {
      listeners.add(listener)
      tell(listener, {
        kind: "catalog",
        gatewayId: LOCAL_GATEWAY_ID,
        catalog: fixtureCatalog,
      })
      return () => listeners.delete(listener)
    },
    send: (message) =>
      live(() => {
        if (message.profileId) {
          const bound = profileBindings.get(message.sessionId)
          const applied =
            bound !== message.profileId &&
            (!message.profileIfUnbound || bound === undefined)
          if (applied) profileBindings.set(message.sessionId, message.profileId)
          message.onProfileBindingResult?.(applied)
        }
        accept(message)
      }),
    profiles: (sessionId) =>
      live(() => {
        const bound = profileBindings.get(sessionId)
        return { profiles: [...sampleProfiles], ...(bound ? { bound } : {}) }
      }),
    appMessage: (sessionId, app, text) =>
      live(() => {
        const held = sessions.get(sessionId)
        if (!held || archived.has(sessionId))
          throw new WorkspaceSourceError("unknown-session")
        if (held.status !== "idle") throw new WorkspaceSourceError("not-waiting")
        accept(
          {
            sessionId,
            initiator: "person",
            messageId: `app-${held.revision}-${schedule.now()}`,
            text,
            model: held.model,
          },
          app,
        )
      }),
    approve: (
      sessionId: string,
      approvalId: string,
      scope: ApprovalScope,
      initiator: Initiator,
      optionId: string,
    ) =>
      audited(
        {
          sessionId,
          approvalId,
          action: scope === "always" ? "allow-always" : "allow-once",
          initiator,
        },
        () => {
          const { transcript, approval } = waiting(sessionId, approvalId)
          offered(approval, scope === "always" ? "always" : "once", optionId)
          const command = approval.command
          putSession({
            ...known(sessionId),
            status: "running",
            now: runningNow(command),
            updatedAt: schedule.now(),
          })
          putTranscript({
            ...transcript,
            approvals: transcript.approvals.filter((asked) => asked.id !== approvalId),
            activity: {
              label: `Running ${command.split(" ").slice(0, 2).join(" ")}`,
              since: schedule.now(),
            },
          })
          later(sessionId, scriptTiming.commandMs, () => {
            const reply = approvedReply(command, scope)
            const current = transcriptOf(sessionId)
            putTranscript({
              ...current,
              activity: null,
              messages: [...current.messages, agentMessage(sessionId, reply.parts)],
            })
            settle(sessionId, reply.preview)
          })
          return known(sessionId).revision
        },
      ),
    answerQuestion: (sessionId, executionId, questionId, choices, initiator) =>
      audited(
        {
          sessionId,
          action: choices === null ? "decline-question" : "answer-question",
          executionId,
          questionId,
          initiator,
        },
        (record) => {
          const transcript = waitingQuestion(sessionId, executionId, questionId)
          const held = transcript.questions?.find(
            (question) =>
              question.executionId === executionId && question.questionId === questionId,
          )
          if (!held) throw new WorkspaceSourceError("not-waiting")
          record({ question: Object.freeze(structuredClone(held)) })
          if (choices !== null) {
            let accepted: readonly QuestionChoice[]
            try {
              accepted = acceptedQuestionChoices(held, choices)
            } catch (error) {
              record({
                choices: Object.freeze(
                  choices.map((choice) =>
                    Object.freeze({
                      key: choice.key,
                      values: Object.freeze([...choice.values]),
                      ...(choice.ownWords === undefined
                        ? {}
                        : { ownWords: choice.ownWords }),
                    }),
                  ),
                ),
              })
              throw error
            }
            record({ choices: accepted })
          }
          return putTranscript({
            ...transcript,
            questions: (transcript.questions ?? []).filter(
              (question) =>
                question.executionId !== executionId ||
                question.questionId !== questionId,
            ),
          }).revision
        },
      ),
    deny: (sessionId, approvalId, initiator, optionId) =>
      audited({ sessionId, approvalId, action: "deny", initiator }, () => {
        const { transcript, approval } = waiting(sessionId, approvalId)
        offered(approval, "deny", optionId)
        const reply = deniedReply(approval.command)
        putTranscript({
          ...transcript,
          approvals: transcript.approvals.filter((asked) => asked.id !== approvalId),
          activity: null,
          messages: [...transcript.messages, agentMessage(sessionId, reply.parts)],
        })
        settle(sessionId, reply.preview)
        return known(sessionId).revision
      }),
    stop: (sessionId, initiator) =>
      audited({ sessionId, action: "stop", initiator }, () => {
        known(sessionId)
        if (!atWork(transcriptOf(sessionId)))
          throw new WorkspaceSourceError("not-waiting")
        stopScript(sessionId)
        putTranscript({
          ...transcriptOf(sessionId),
          activity: null,
          approvals: [],
          questions: [],
        })
        return putSession({
          ...known(sessionId),
          status: "idle",
          now: undefined,
          updatedAt: schedule.now(),
        }).revision
      }),
    setModel: (sessionId, { agent, modelId }, { requestId }) =>
      live(() => {
        const held = sessions.get(sessionId)
        if (!held || archived.has(sessionId))
          throw new WorkspaceModelError("unknown-session", false)
        const transcript = transcriptOf(sessionId)
        if (atWork(transcript)) throw new WorkspaceModelError("unavailable", false)
        const listed = catalogModels(fixtureCatalog).find(
          (model) =>
            model.modelId === modelId && agentForProvider(model.provider) === agent,
        )
        if (!listed) throw new WorkspaceModelError("not-supported", false)
        const model = { provider: listed.provider, modelId }
        putTranscript({ ...transcript, agent, model })
        putSession({ ...held, model, updatedAt: schedule.now() })
        return {
          requestId,
          model: modelId,
          approvalMode: transcript.access?.mode ?? "ask",
          effect: "nextTurn" as const,
        }
      }),
    setAccess: (sessionId, mode, initiator) =>
      audited({ sessionId, action: "set-access", access: mode, initiator }, () => {
        known(sessionId)
        const transcript = transcriptOf(sessionId)
        if (atWork(transcript)) throw new WorkspaceSourceError("unavailable")
        return putTranscript({
          ...transcript,
          access: { mode, modes: ["ask", "auto", "full"] },
        }).revision
      }),
    setUsageLimitAutoContinue: (enabled, initiator) =>
      audited(
        { sessionId: "gateway", action: "usage-limit-auto-continue", initiator },
        () => {
          let revision = 0
          for (const transcript of transcripts.values())
            revision = putTranscript({
              ...transcript,
              usageLimitAutoContinue: enabled,
            }).revision
          return revision
        },
      ),
    setPinned: (sessionId, pinned, initiator) =>
      audited(
        { sessionId, action: pinned ? "pin" : "unpin", initiator },
        () => putSession({ ...known(sessionId), pinned }).revision,
      ),
    chatFate: (sessionId) =>
      live(() =>
        deleted.has(sessionId)
          ? "deleted"
          : archived.has(sessionId) || sessions.has(sessionId)
            ? "kept"
            : "missing",
      ),
    archive: (sessionId, initiator) =>
      audited({ sessionId, action: "archive", initiator }, () => {
        const revision = known(sessionId).revision + 1
        closeSideChats(sessionId)
        stopScript(sessionId)
        sessions.delete(sessionId)
        archived.add(sessionId)
        emit({ kind: "session-removed", sessionId, revision })
        return revision
      }),
    setCompanion: (sessionId, companion, initiator) =>
      audited({ sessionId, action: "set-companion", initiator }, () => {
        const transcript = transcripts.get(sessionId) ?? emptyTranscript(sessionId)
        return putTranscript({
          ...transcript,
          companions: withCompanion(transcript.companions, companion),
        }).revision
      }),
    pressTimer: (sessionId, _press, initiator) =>
      audited(
        { sessionId, action: "press-timer", initiator },
        () => (transcripts.get(sessionId) ?? emptyTranscript(sessionId)).revision,
      ),
    removeCompanion: (sessionId, companion, initiator) =>
      audited({ sessionId, action: "remove-companion", initiator }, () => {
        const transcript = transcripts.get(sessionId) ?? emptyTranscript(sessionId)
        const gone = companionKey(companion)
        return putTranscript({
          ...transcript,
          companions: transcript.companions?.filter(
            (each) =>
              companionKey(each) !== gone ||
              (companion.at !== undefined && each.at !== companion.at),
          ),
        }).revision
      }),
    rename: (sessionId, typed, initiator) =>
      audited({ sessionId, action: "rename", title: typed, initiator }, () => {
        const title = conversationTitle(typed)
        const session = known(sessionId)
        return title === null || title === session.title
          ? session.revision
          : putSession({ ...session, title }).revision
      }),
    fork: (sessionId, initiator) => {
      const forked = crypto.randomUUID()
      return audited({ sessionId, action: "fork", initiator }, () => {
        const session = known(sessionId)
        const copied = transcriptOf(sessionId).messages.flatMap((message) =>
          message.role === "user" || message.role === "agent"
            ? [
                {
                  id: `/handoff:${forked}/${message.id}`,
                  role: message.role,
                  at: message.at,
                  parts: message.parts.filter((part) => part.kind === "text"),
                },
              ]
            : [],
        )
        putTranscript({
          ...emptyTranscript(forked),
          messages: [
            ...copied,
            {
              id: `/handoff:${forked}`,
              role: "handoff",
              at: schedule.now(),
              parts: [],
              handoff: { kind: "fork", omittedTurns: 0 },
            },
          ],
        })
        putSession({
          ...session,
          id: forked,
          status: "idle",
          now: undefined,
          pinned: false,
          unread: false,
          startedAt: schedule.now(),
          updatedAt: schedule.now(),
        })
        return session.revision
      }).then(() => forked)
    },
    startSideChat: (sessionId, initiator) => {
      const side = crypto.randomUUID()
      return audited({ sessionId, action: "start-side-chat", initiator }, () => {
        const { ask: _ask, questions: _questions, ...session } = known(sessionId)
        if (session.sideOf !== undefined || sideChatsOf(sessionId).length > 0)
          throw new WorkspaceSourceError("unavailable")
        putTranscript(emptyTranscript(side))
        putSession({
          ...session,
          id: side,
          sideOf: sessionId,
          status: "idle",
          now: undefined,
          pinned: false,
          unread: false,
          startedAt: schedule.now(),
          updatedAt: schedule.now(),
        })
        return session.revision
      }).then(() => side)
    },
    delete: (sessionId, initiator) =>
      audited({ sessionId, action: "delete", initiator }, () => {
        closeSideChats(sessionId)
        return erase(sessionId)
      }),
    keepFollowing: () => {},
    markRead: (sessionId) =>
      live(() => {
        const session = known(sessionId)
        if (session.unread) putSession({ ...session, unread: false })
      }),
    audit: () => entries,
    dispose() {
      disposed = true
      for (const sessionId of [...scripts.keys()]) stopScript(sessionId)
      listeners.clear()
    },
  }
}

function run<T>(work: () => T): Promise<T> {
  return new Promise((resolve, reject) => {
    queueMicrotask(() => {
      try {
        resolve(work())
      } catch (error) {
        reject(error)
      }
    })
  })
}

function unasked({ ask: _answered, ...summary }: SessionSummary): SessionSummary {
  return summary
}
