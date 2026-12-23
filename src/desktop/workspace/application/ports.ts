import type { ChatFate } from "../model/session-lifecycle"
import type { LibraryAsk, LibraryPage } from "../model/artifact-library"
import type { AgentRuntimeStatus } from "@nessa/client/internal"
import type { HeldRuntimes } from "../model/agent-runtimes"
import type { SignInAgent } from "../../../provider-authentication/model/recovery"
import type { OutputPin } from "../model/output-pins"
import type { TerminalEntry } from "../model/terminal"
import type { ModelReceipt, ModelSelection, ModelAttempt } from "../model/model-choice"
import type { ShownWindow } from "../model/shown-window"
import type { WindowChange, WindowChangeOutcome } from "../model/window-change"
import type { FailureDiagnostic } from "../model/failure"
import type { DraftImage } from "../model/draft-images"
import type { ChatProfiles } from "../model/team-chat-profile"
import type { ModelCatalog } from "../../model/model-catalog"
import type {
  ArtifactAnchor,
  ArtifactAsk,
  ArtifactBase,
  ArtifactChange,
  ArtifactComment,
  ArtifactCommentAnswer,
  ArtifactCommitCause,
  ArtifactCommitOutcome,
  ArtifactKey,
  ArtifactRevision,
  ArtifactThreadEdit,
  ArtifactVersion,
} from "../model/artifacts"
import type { DraftState, SentCommit, StoredDraft } from "../model/artifact-draft"
import type { SandboxOrigin } from "../../widgets/app/application/ports"
import type { LiveDocs } from "../../live-docs"
/**
 * What the workspace needs from whoever holds the sessions: the one port a
 * backend implements to attach. `adapters/gateway/` implements it over the
 * gateway's conversations, and `adapters/in-memory/` with sample data and
 * scripted replies; no view knows which.
 *
 * Every answer is the workspace's own types. Updates arrive as replacements —
 * a session's whole summary, a transcript's whole current state — each with
 * the source's revision of it (`model/revision.ts`), counted from 1, so
 * applying one twice, or out of step with a read, cannot duplicate or undo
 * anything: the newer revision wins whichever arrived first. A conversation
 * includes each message sent to it under the id it was sent with.
 *
 * A summary may say what is going on in its session now
 * (`SessionSummary.now`): the source's one-line account of its turn, which
 * the overview's peek shows as it is. It is part of the summary and follows
 * its revisions — a newer summary without one says there is nothing to say
 * — and it may lag or lead the conversation, which arrives on its own
 * revisions. The window shows nothing where the source says nothing; it
 * never writes one of its own.
 *
 * The stream of updates may lose some: a connection that drops, a listener
 * that joins late. Nothing here asks the source to replay them. A read of the
 * index is the resync instead: its sessions are every session the source
 * held when it answered, so one it no longer lists is taken out, and the
 * conversations on screen are read again (`loadWorkspace`). The source says
 * when it may have lost updates — it reconnected, or found a gap in its
 * stream — with a `resync` on the stream, and the window reads the index
 * again (`followWorkspace`). A source that cannot tell never sends one, and
 * the window then resyncs only when it is opened or asked to (Try Again).
 */
import type { StageMismatch, WorkspaceFailureReason } from "../model/failure"
import type {
  Channel,
  ChannelOwner,
  ModelRef,
  WorkspaceIndex,
  SessionSummary,
} from "../model/workspace-index"
import type {
  ChannelDraft,
  ChannelFailure,
  OwnerOption,
  ResourceKind,
} from "../model/channel-draft"
import type { PaneRoom } from "../../split-panes/model/pane-sizing"
import type { QuestionChoice, Transcript } from "../model/transcript"
import type { Decision } from "../model/decisions"
import type {
  DecisionInsights,
  HelperChange,
  ForgetAnswer,
  HelperQueue,
  HelperSaved,
  HelperScopeState,
  ShownAnyway,
  ProjectRulesList,
  ReasonAnswer,
  RuleAnswer,
  RuleChange,
} from "../model/decision-insights"
import type {
  CallAct,
  CallActAnswer,
  CallNotice,
  CallState,
} from "../model/decisions-call"
import type {
  ChangedFile,
  ReadAnswer,
  Side,
  SideAnswer,
  GuideAnswer,
} from "../model/changes"
import type { AgentsFilter } from "../model/overview/filter"
import type {
  ShareGrant,
  ShareRequest,
  SharingChoices,
  SharingFailure,
} from "../model/sharing"
import type { QuestionFlights } from "./question-flights"
import type { AccessMode } from "../model/access"

/**
 * A message sent to a session, as the source is asked to deliver it. Sent
 * while an approval waits, it moves the turn on and lets the approval go —
 * a consequential change the source records, with who sent it.
 */
export interface OutgoingMessage {
  readonly sessionId: string
  /** Who sent it: the person at the composer, or an agent. */
  readonly initiator: Initiator
  /**
   * The message's identity, minted when it was written; the source keeps it.
   * Sending an id the source already took does nothing: a message sent again
   * after a refusal that was not one is taken once.
   */
  readonly messageId: string
  readonly text: string
  /**
   * The images the person put on it, in order: the source uploads each into
   * the conversation, reading it from its object URL, and sends the message
   * naming what the conversation holds. Uploaded again with each attempt;
   * one the conversation already holds is not sent twice.
   */
  readonly images?: readonly DraftImage[]
  /** The person said it aloud; the source records the claim with the turn. */
  readonly spoken?: true
  readonly artifact?: ArtifactAsk
  /** The model the turn runs on, chosen in the composer. */
  readonly model: ModelRef
  readonly expectedAskId?: string
  readonly returnsAsk?: true
  readonly followUpOf?: string
  readonly voiceGrantId?: string
  readonly selection?: ModelSelection
  readonly queued?: true
  readonly profileId?: string
  readonly profileRequestId?: string
  readonly profileIfUnbound?: boolean
  readonly onProfileBindingResult?: (applied: boolean) => void
  /**
   * Present while the source has not spoken of the session — its first
   * message, one sent before the source answered the first, or one sent after
   * the first was refused: the session begins with it, under this id. Taking
   * it is idempotent: a session that has begun is not begun again, and the
   * message joins it.
   */
  readonly start?: {
    readonly channelId: string
    readonly title: string
    /** The access chosen before it began; the source's default when absent. */
    readonly access?: AccessMode
  }
}

export type WorkspaceUpdate =
  /** A session began or changed; the summary replaces whatever was held. */
  | { readonly kind: "session"; readonly session: SessionSummary }
  /**
   * A session left the lists (archived). Its revision is counted with the
   * session's summary, not its conversation: the removal is the summary's
   * next revision, so a summary at a higher one — the session listed again —
   * outranks it, and one at or below it stays out.
   */
  | {
      readonly kind: "session-removed"
      readonly sessionId: string
      readonly revision: number
    }
  /** A session's conversation changed; the transcript replaces whatever was held. */
  | { readonly kind: "transcript"; readonly transcript: Transcript }
  /**
   * The stream may have lost updates — the source reconnected, or found a
   * gap in what it sent. It carries nothing to apply: the window reads the
   * index again, and every conversation on screen, to catch up.
   */
  | { readonly kind: "resync" }
  | {
      readonly kind: "catalog"
      readonly gatewayId: string
      readonly catalog: ModelCatalog
    }
  | {
      readonly kind: "runtimes"
      readonly gatewayId: string
      readonly runtimes: HeldRuntimes<AgentRuntimeStatus>
    }

/** How the person answered an approval. */
export type ApprovalScope = "once" | "always"

/**
 * Who made a decision the source is asked to carry out: the person, by the
 * window's own controls, or an agent dispatching the same command.
 */
export type Initiator = "person" | "agent"

/**
 * Every call settles: it answers, or rejects — with a typed
 * `WorkspaceSourceError` when the source refuses, and on a timeout of the
 * adapter's own when it cannot tell. The window holds nothing open for a call
 * that never settles; a read or a send left hanging stays "reading" or
 * "sending" for good.
 */
export interface WorkspaceSource {
  /**
   * Sections, channels and every session's summary: all the source holds when
   * it answers. A session it does not list is gone — the resync for updates
   * the stream lost.
   */
  index(): Promise<WorkspaceIndex>
  /** One session's conversation as it stands. */
  transcript(sessionId: string, freshness?: "fresh"): Promise<Transcript>
  /** Changes to any session, until the returned function is called. */
  subscribe(listener: (update: WorkspaceUpdate) => void): () => void
  send(message: OutgoingMessage): Promise<void>
  profiles?(sessionId: string, channelId?: string): Promise<ChatProfiles>
  /**
   * Leaves a note in a chat shared with the person to comment on: the owner
   * and the chat's readers see it, and the agent is never handed it. A note
   * whose answer was lost is sent again with its first identity.
   */
  comment?(sessionId: string, text: string): Promise<void>
  startFresh?(sessionId: string): Promise<boolean>
  /**
   * Allows, or refuses, what a session's agent waits to run. Like pinning and
   * archiving, a consequential call: the in-memory source records it — what
   * was asked, who asked it — as it begins to carry the call out, before the
   * effect, in the order calls are carried out, and then what became of it,
   * so a refused or failed one is on record too. The gateway's source records
   * nothing itself: what it sends is the gateway's to record, as this
   * window's authenticated caller (not person or agent), and what it refuses
   * without sending — an "always" answer other than the review's project
   * allow, a pin, a session taken out — is on
   * no record.
   * Resolves once the source has taken the answer; the conversation that no
   * longer asks reaches
   * subscribers as an update — before the call resolves where the source can
   * say it by then (the in-memory source always can), after it otherwise.
   * The window holds the answer as given until that conversation arrives
   * (`withTranscript` in `workspace-state.ts`).
   * `optionId` is the option the person chose. Two options may decide the
   * same way; the source submits this one, and refuses one the review does
   * not offer.
   */
  approve(
    sessionId: string,
    approvalId: string,
    scope: ApprovalScope,
    initiator: Initiator,
    optionId: string,
  ): Promise<void>
  deny(
    sessionId: string,
    approvalId: string,
    initiator: Initiator,
    optionId: string,
  ): Promise<void>
  /**
   * Reads again, now, a review or a question whose content could not be read
   * (`Approval.loading` or `TranscriptQuestion.loading` "failed"), named by
   * the approval's id or the question's key. A source that reads nothing
   * after a view leaves it out.
   */
  retryReview?(sessionId: string, approvalId: string): void
  chatFate?(sessionId: string): Promise<ChatFate>
  loadEarlier?(sessionId: string, wanted: readonly number[]): Promise<boolean>
  /**
   * Answers a question the session's agent is waiting on, or declines it
   * (`choices` null). Resolves once the source has taken the answer. The
   * question leaves the conversation when a later read no longer lists it.
   * The gateway's source records nothing itself: the gateway records the
   * answer as this window's authenticated caller. `key` is the question's
   * own (`TranscriptQuestion.key`) where the source gave it one; a source
   * that keys its questions refuses an answer without it, or naming
   * another, as `not-waiting`.
   */
  answerQuestion(
    sessionId: string,
    executionId: string,
    questionId: string,
    choices: readonly QuestionChoice[] | null,
    initiator: Initiator,
    key?: string,
  ): Promise<void>
  /**
   * Stops the turn the session's agent is at work on (`atWork`): cancels it
   * where it runs, and lets go whatever it waits on. Refused `not-waiting`
   * when no turn is at work. Resolves once the source has taken it; the
   * conversation that no longer runs reaches subscribers as an update. Like
   * an answer, the gateway's source records nothing itself: the gateway
   * records the stop as this window's authenticated caller.
   */
  stop(sessionId: string, initiator: Initiator): Promise<void>
  setModel(
    sessionId: string,
    selection: ModelSelection,
    attempt: ModelAttempt,
    initiator: Initiator,
  ): Promise<ModelReceipt>
  /**
   * Changes the approval preset the session's agent runs at (`access.ts`),
   * for every review decided after it. Resolves once the source has
   * committed it; the conversation saying so reaches subscribers as an
   * update. A source that cannot change it now refuses: the gateway changes
   * it only while no turn runs (`conversation.setApprovalMode`), and refuses
   * one the session's model does not offer. Like an answer, the gateway's
   * source records nothing itself: the gateway records the change, its
   * refusal included, as this window's authenticated caller.
   */
  setAccess(sessionId: string, mode: AccessMode, initiator: Initiator): Promise<void>
  /**
   * Turns this gateway's usage-limit continuation preference on or off.
   * It is shared by every conversation. Resolves after a fresh authoritative
   * snapshot has reached subscribers for every currently followed conversation.
   * That snapshot may include a newer choice from another client. A refresh
   * failure rejects rather than projecting the receipt as a conversation.
   * The gateway records the change as this window's caller.
   */
  setUsageLimitAutoContinue(enabled: boolean, initiator: Initiator): Promise<void>
  /**
   * Pins or unpins a session. Resolves once the session's changed summary has
   * reached subscribers: the window shows the pin from that update alone.
   */
  setPinned(sessionId: string, pinned: boolean, initiator: Initiator): Promise<void>
  /**
   * Archives a session. Resolves once its `session-removed` update has reached
   * subscribers: the window takes the session out on that update alone, so a
   * removal has one path whoever asked for it.
   */
  archive(sessionId: string, initiator: Initiator): Promise<void>
  /**
   * Gives a session a title of the person's own, which later messages keep:
   * `title` is what they typed, and the source keeps of it what its store
   * does (the gateway's `conversationTitle`), or nothing when nothing is
   * left of it. Resolves once the session's
   * changed summary has reached subscribers: the window shows the new title
   * from that update alone. A session the source has not spoken of has no
   * title to change and is refused `unknown-session`.
   */
  rename(sessionId: string, title: string, initiator: Initiator): Promise<void>
  /**
   * Starts a new session from a copy of this one's turns, on its model and
   * access, and answers its id once its summary has reached subscribers.
   * Its transcript shows the copied turns first, then the line saying they
   * were copied (`HandoffMessage`); its agent is given them with its first
   * message. A session the source has not spoken of has nothing to copy and
   * is refused `unknown-session`.
   */
  fork(sessionId: string, initiator: Initiator): Promise<string>
  /**
   * Deletes a session for good: its conversation, uploads and summary are
   * erased where the source keeps them. Resolves once its `session-removed`
   * update has reached subscribers, the one path a removal takes, as for an
   * archive.
   */
  delete(sessionId: string, initiator: Initiator): Promise<void>
  markRead(sessionId: string): Promise<void>
  /**
   * The session the window holds off screen (`heldSession`: a voice call
   * talks to it), or null. A source that follows only so many conversations
   * keeps following this one past its limit, and follows it again if it had
   * let it go, so what the call waits for still arrives.
   */
  keepFollowing(sessionId: string | null): void
}

/** The source's refusal: a typed reason (`model/failure.ts`), never a sentence. */
export class WorkspaceSourceError extends Error {
  readonly reason: WorkspaceFailureReason
  readonly stages?: StageMismatch

  static beforeAnswerSubmission(
    error: unknown,
    expectedAskId: string | undefined,
  ): never {
    if (expectedAskId === undefined) throw error
    const refusal = error instanceof WorkspaceSourceError ? error : undefined
    throw new WorkspaceSourceError(
      failureReason(error),
      refusal?.stages,
      refusal?.diagnostic,
      false,
    )
  }

  constructor(
    reason: WorkspaceFailureReason,
    stages?: StageMismatch,
    readonly diagnostic?: FailureDiagnostic,
    readonly uncertain?: boolean,
  ) {
    super(`The workspace source refused: ${reason}`)
    this.name = "WorkspaceSourceError"
    this.reason = reason
    this.stages = stages
  }
}

/** A model control's uncertainty is preserved independently of its reason. */
export class WorkspaceModelError extends WorkspaceSourceError {
  declare readonly uncertain: boolean

  constructor(
    reason: WorkspaceFailureReason,
    uncertain: boolean,
    diagnostic?: FailureDiagnostic,
  ) {
    super(reason, undefined, diagnostic, uncertain)
    this.name = "WorkspaceModelError"
  }
}

/**
 * Why a call to the source failed, by its type: the one place that tells a
 * refusal from a fault. Anything but the source's own typed refusal is a
 * fault, not an answer: it is logged as one, and taken as `unavailable`.
 */
export function failureReason(error: unknown): WorkspaceFailureReason {
  if (error instanceof WorkspaceSourceError) return error.reason
  console.error("The workspace source failed unexpectedly", error)
  return "unavailable"
}

/** Both stages, when a refusal is that the window and the server disagree. */
export function failureStages(error: unknown): StageMismatch | null {
  return error instanceof WorkspaceSourceError &&
    error.reason === "wrong-stage" &&
    error.stages
    ? error.stages
    : null
}

/**
 * The decisions an agent asked the person in a chat, and what became of
 * each (`model/decisions.ts`): the gateway keeps them
 * (`adapters/gateway/decisions-gateway.ts`), the sample keeps a few of its
 * own (`adapters/in-memory/sample-decisions.ts`). A read that fails rejects;
 * nothing is guessed in its place.
 */
export interface DecisionSource {
  decisions(sessionId: string): Promise<readonly Decision[]>
  /** Hold, or let go, auto-pick on one waiting decision; false when it no longer waits. */
  pauseAutoPick(sessionId: string, askId: string, paused: boolean): Promise<boolean>
}

export interface DecisionInsightsSource {
  workspaceId?(): string
  read(projectId: string | null): Promise<DecisionInsights>
  rules(projectId: string): Promise<ProjectRulesList>
  queue(): HelperQueue
  readQueueAgain(): void
  explain(sessionId: string, askId: string, reason: string): Promise<ReasonAnswer>
  changeRule(projectId: string, change: RuleChange): Promise<RuleAnswer>
  helper(projectId: string | null): Promise<HelperScopeState>
  setHelper(
    projectId: string | null,
    change: HelperChange,
    baseRev: number,
  ): Promise<HelperSaved>
  forgetNote(noteId: string): Promise<ForgetAnswer>
  showAnyway(sessionId: string, askId: string): Promise<ShownAnyway>
  subscribe(listener: () => void): () => void
}

export interface Dictation {
  stop(): Promise<string>
  cancel(): void
}

export interface DecisionsCallSource {
  start(): Promise<"started" | "refused" | "unavailable">
  end(): void
  read(): CallState
  subscribe(listener: () => void): () => void
  onAct(handler: (act: CallAct) => CallActAnswer): () => void
  tell(notice: CallNotice): void
  dictate(): Dictation
}

export interface ChangesSource {
  read(sessionId: string): Promise<ReadAnswer>
  file(
    sessionId: string,
    version: string,
    file: ChangedFile,
    side: Side,
  ): Promise<SideAnswer>
  guide(sessionId: string): Promise<GuideAnswer | null>
}

/**
 * Who a session is shared with, and sharing it (nessa_ui#128, #129): the
 * gateway's `conversation.share`, `.unshare` and `.shares`, the linked
 * devices it could be shared with, and the hosts the owner's turns may run
 * commands on. `adapters/gateway/sharing-gateway.ts` implements it over the
 * window's client, `adapters/in-memory/in-memory-sharing.ts` for the sample
 * and tests. Every call settles: it answers, or rejects with a typed
 * `SharingError`, `unanswered` when no answer came and it is not known
 * whether the change was made. A share or revoke is retried under the same
 * `requestId` only by asking again with it; the window does not, and reads
 * the grants again after either outcome instead. A share or revoke built on
 * a grant names its policy revision, and is refused `changed` when the grant
 * has moved since.
 */
export interface SharingSource {
  /** The session's grants, oldest first. */
  grants(sessionId: string): Promise<readonly ShareGrant[]>
  /** The devices a session may be shared with, and the hosts and bounds a Drive grant is held to. */
  choices(): Promise<SharingChoices>
  /**
   * Grant `request.role` to its device, or replace what that device holds.
   * Answers the grant's policy revision once the share is made.
   */
  share(sessionId: string, request: ShareRequest, requestId: string): Promise<number>
  /**
   * Take away what the device holds on the session, while it still holds
   * the grant at `expectedPolicyRevision`.
   */
  unshare(
    sessionId: string,
    credentialId: string,
    expectedPolicyRevision: number,
    requestId: string,
  ): Promise<void>
}

/** A sharing call's refusal, by kind (`model/sharing.ts`), never a sentence. */
export class SharingError extends Error {
  readonly reason: SharingFailure

  constructor(reason: SharingFailure) {
    super(`Sharing refused: ${reason}`)
    this.name = "SharingError"
    this.reason = reason
  }
}

/**
 * Why a sharing call failed, by its type. Anything but the source's own
 * typed refusal is a fault, logged as one and taken as `unanswered`.
 */
export function sharingFailure(error: unknown): SharingFailure {
  if (error instanceof SharingError) return error.reason
  console.error("Sharing failed unexpectedly", error)
  return "unanswered"
}

/**
 * Making channels (`channel.create`): `adapters/gateway/channel-gateway.ts`
 * over the window's client, `adapters/in-memory/in-memory-channels.ts` for
 * the sample and tests. A made channel is answered with its id as the index
 * names it, and the source's index lists it from then on. A call settles: it
 * answers, or rejects with a typed `ChannelCreationError`. Asking again with
 * the same `requestId` and the same draft answers the channel it made.
 */
export interface ChannelSource {
  create(draft: ChannelDraft, requestId: string): Promise<Channel>
  /** Whether `create` takes the draft's issue source (a gateway that mirrors GitHub). */
  readonly issueSources?: boolean
  /**
   * Turn a made channel's coordinator on or off. Off keeps its chat and
   * threads; on again answers the same main conversation id. Absent where
   * channels cannot be changed.
   */
  setCoordinator?(channelId: string, on: boolean, requestId: string): Promise<Channel>
  setDefaults?(channelId: string, model: ModelRef, requestId: string): Promise<Channel>
  /**
   * Where a project's new sessions start, from the version the window read:
   * its own gateway (`null`), or its twin on a box. Refused `place-changed`
   * when the version moved, `box-not-found` for a box not the person's.
   */
  setHome?(
    channelId: string,
    expectedVersion: number,
    home: { readonly box: string; readonly channel: string } | null,
    requestId: string,
  ): Promise<Channel>
  packFolder?(channelId: string, requestId: string): Promise<FolderPack>
  readPack?(channelId: string, digest: string, offset: number): Promise<Uint8Array>
  readIcon?(channelId: string): Promise<string | null>
  /**
   * Who the person may give a channel on `gatewayId` to (`owner.choices`):
   * themself, then each team they reach. Absent where channels have no
   * owners to choose.
   */
  ownerChoices?(gatewayId: string): Promise<readonly OwnerOption[]>
  /**
   * Who reaches work `owner` owns on `gatewayId` (`owner.people`), the person
   * first. `complete` is false when the gateway listed only the first of them.
   */
  ownerPeople?(gatewayId: string, owner: ChannelOwner): Promise<OwnerPeople>
  /**
   * Give a made channel, with its conversations, to `to` (`owner.transfer`).
   * Refused with the gateway's reason as a `ChannelCreationError`.
   */
  transferOwner?(channelId: string, to: ChannelOwner, requestId: string): Promise<void>
  seedFolder?(
    channelId: string,
    piece: FolderPiece,
    requestId: string,
  ): Promise<{ readonly received: number; readonly seeded: boolean }>
}

/** The people `owner.people` lists, and whether that is all of them. */
export interface OwnerPeople {
  readonly people: readonly OwnerPerson[]
  readonly complete: boolean
}

/** A person who reaches an owner's work, as `owner.people` lists them. */
export interface OwnerPerson {
  readonly principalId: string
  readonly displayName?: string
  readonly you: boolean
}

export interface FolderPack {
  readonly size: number
  readonly digest: string
}

export interface FolderPiece extends FolderPack {
  readonly offset: number
  readonly data: Uint8Array
}

/**
 * What switching a project to the cloud needs besides its channels
 * (project-place.md): Boat's sign-in on the Mac's gateway, the person's box
 * and its gateway, and the Mac gateway's own identity for a twin's root.
 */
export interface CloudPlaces {
  /** Whether Boat is signed in on the Mac's gateway. */
  boat(): Promise<"connected" | "signed-out" | "locked">
  /** Opens Boat's sign-in in the browser and waits for how it ended. */
  signIn(): Promise<"connected" | "failed" | "locked">
  /** The person's Boat box, enrolled: never enrolled again while it works. */
  box(): Promise<{ readonly gatewayId: string; readonly boxId: string }>
  /** Resolves once the box's gateway answers, waking it when it sleeps. */
  reach(gatewayId: string): Promise<void>
  /** The Mac gateway's own identity. */
  identity(): Promise<string>
}

/** Why a channel was not made, by kind (`model/channel-draft.ts`), never a sentence. */
export class ChannelCreationError extends Error {
  readonly reason: ChannelFailure

  constructor(reason: ChannelFailure) {
    super(`Channel refused: ${reason}`)
    this.name = "ChannelCreationError"
    this.reason = reason
  }
}

/**
 * Why making a channel failed, by its type. Anything but the source's own
 * typed refusal is a fault, logged as one and taken as `unavailable`.
 */
export function channelFailure(error: unknown): ChannelFailure {
  if (error instanceof ChannelCreationError) return error.reason
  console.error("Making a channel failed unexpectedly", error)
  return "unavailable"
}

/**
 * The system's own pickers, for the paths a channel names: its folder, and
 * the files and folders attached to it. Each answers absolute paths, or none
 * when the person cancelled. Absent where the window has no native picker
 * (a browser, or Linux until it has its own dialog), and then the flow offers
 * only a folder made for the channel and no resources.
 */
export interface PathPicker {
  /** The person's home folder, to write paths under it from `~`; null when unknown. */
  home(): Promise<string | null>
  folder(): Promise<string | null>
  /** Files, or folders: one kind at a time, as not every system's picker chooses both. */
  resources(kind: "files" | "folders"): Promise<readonly string[]>
  /**
   * Files and folders dragged onto the window, as the system names them:
   * `dragging` while a drag that carries paths is over it, `began` as a drop
   * lands, and `dropped` with what it let go of, named as `began` was and
   * possibly seconds later. Answers how to stop watching. Absent where the
   * window is never told of a drop.
   */
  drops?(watch: PathDropWatch): () => void
}

/** What a watch on dragged paths is told. */
export interface PathDropWatch {
  dragging(over: boolean): void
  began(drop: string): void
  /** `unread` counts paths past what a channel holds, which were not looked at. */
  dropped(drop: string, paths: readonly DroppedPath[], unread: number): void
}

/** One dragged path, and whether it is a file or a folder. */
export interface DroppedPath {
  readonly path: string
  readonly kind: ResourceKind
}

/**
 * What the workspace's commands are given, from composition: the source, and
 * the other outside things they need — the time, fresh ids for what the
 * person creates (a new session, a message), and the room the panes have on
 * the page. Tests pass their own.
 */
export interface WorkspaceDependencies {
  /** Opens the provider login flow; resolution confirms launch, not sign-in. */
  readonly providerLoginAvailable?: (provider: SignInAgent) => Promise<boolean>
  readonly signInToProvider?: (provider: SignInAgent) => Promise<void>
  readonly workspace: WorkspaceSource
  readonly now: () => number
  readonly newId: () => string
  /**
   * The room the panes have now, as laid out (`adapters/dom/measure.ts`), or
   * nothing when no workspace is on the page. Every command that changes the
   * layout asks it, whoever dispatches it, and with nothing measured places
   * nothing new.
   */
  readonly measure: () => PaneRoom | undefined
  /**
   * The room last laid out, without reading the page (`paintedRoom`). A
   * click that opens a pane uses it so the click does not force layout.
   * Absent, or nothing painted yet, and the command measures.
   */
  readonly paintedRoom?: () => PaneRoom | undefined
  /**
   * Where the Agents overview's filter is remembered between launches: read
   * once, into the store's first state, and written on each change
   * (`effects.ts`). The store owns the filter; this only keeps it.
   */
  readonly overviewFilter: RememberedFilter
  /**
   * Where published files pinned to the sidebar are remembered between
   * launches, as the overview's filter is. Absent: pins last this window.
   */
  readonly outputPins?: RememberedPins
  /** Where published files are deleted. Absent: the window offers no Delete. */
  readonly outputs?: PublishedOutputs
  readonly artifacts?: ArtifactSource
  readonly artifactChanges?: ArtifactChanges
  readonly artifactDrafts?: ArtifactDrafts
  readonly liveDocs?: LiveDocs
  readonly pageSandbox?: SandboxOrigin
  /**
   * Asks already on their way, for this composed store. A second card joins
   * the send when its choices and initiator match, and hears how it settled.
   * A different answer does not (`question-flights.ts`).
   */
  readonly questionFlights: QuestionFlights
  /**
   * Who a session is shared with, and sharing it. Absent where the window
   * has nothing to share through — a source composition was handed with no
   * gateway — and a session's menu then offers no Share.
   */
  readonly sharing?: SharingSource
  /**
   * Where what the window shows is told, for the person's agents to read
   * (`effects.ts`). Absent where nobody could read it: the sample workspace,
   * or a source composition was handed with no gateway.
   */
  readonly windowPublisher?: WindowPublisher
  /**
   * Where the changes the person's agents, or their CLI, ask of this window
   * arrive (`store.ts` carries them out). Absent where nobody could ask:
   * beside no gateway.
   */
  readonly windowCommands?: WindowCommandInbox
  /**
   * Where channels are made. Absent where the window cannot make one, and
   * the sidebar's add button then says so.
   */
  readonly channels?: ChannelSource
  /** Where it runs, for a project switched to the cloud; absent, it is not offered. */
  readonly cloudPlaces?: CloudPlaces
  /** The system's pickers for a channel's paths; absent where there are none. */
  readonly paths?: PathPicker
  readonly terminals?: TerminalSource
  /**
   * Multi-gateway connection registry (ADR 1417, #1419). Absent in sample /
   * single-source test fixtures.
   */
  readonly gatewayRegistry?: import("./gateway-registry").GatewayRegistryPort
  readonly activeWorkspace?: import("./active-workspace").ActiveWorkspacePort
}

/** What a new terminal is asked for: a shell in a channel, or a Run in a conversation. */
export type TerminalOpenRequest =
  | { readonly kind: "shell"; readonly channelId?: string }
  | { readonly kind: "run"; readonly conversationId: string; readonly command: string }

/** A grid in cells. */
export interface TerminalFit {
  readonly cols: number
  readonly rows: number
}

/**
 * The person's terminals on the gateway. The gateway owns each terminal and
 * lays its screen out; the window lists them, shows them in views and types
 * into them. Agents never reach this.
 */
export interface TerminalSource {
  /** The list now, then each change, whole, for as long as the window follows. */
  follow(onList: (terminals: readonly TerminalEntry[]) => void): () => void
  /**
   * Start one. `requestId` makes a retry answer the terminal the first try
   * started. Rejects with a `TerminalOpenError`.
   */
  open(
    request: TerminalOpenRequest,
    requestId: string,
    fit: TerminalFit,
  ): Promise<TerminalEntry>
  /** A new view of a terminal: a pane, or a Run block's output. */
  view(terminalId: string): TerminalView
  /** Type into a terminal with no view of it: a Run block's stop sends Control-C. */
  input(terminalId: string, bytes: Uint8Array): void
  /** End a terminal. It leaves the list. */
  close(terminalId: string): Promise<void>
  /** The person's own name for a terminal; the list shows it once the gateway says so. */
  rename(terminalId: string, title: string): Promise<void>
}

/**
 * One view of a terminal. Nothing shows until its first `fit`, which attaches
 * it with that fit; after a reconnect it attaches again on its own.
 */
export interface TerminalView {
  /** This view's messages, as pty-runtime protocol objects. */
  subscribe(listener: (message: TerminalProtocolMessage) => void): () => void
  /** The grid the view's box holds. The first one attaches the view. */
  fit(fit: TerminalFit): void
  /** The person is typing here: the terminal takes this view's fit. */
  focus(fit: TerminalFit): void
  input(bytes: Uint8Array): void
  history(start: number, count: number): void
  /** Stop showing it here. The terminal keeps running. */
  release(): void
}

/** One pty-runtime client protocol message, as parsed. The view's component reads it. */
export type TerminalProtocolMessage = { readonly type: string } & Readonly<
  Record<string, unknown>
>

/**
 * Tells the gateway what the window shows. Fire and forget: the newest word
 * wins, it is said again whenever the window connects again, and a window
 * that could not say it shows the person nothing different.
 */
export interface WindowPublisher {
  /** This window's own id, the same on each of its connections. */
  readonly windowId: string
  /** What the window shows now, or `null` when it draws no panes. */
  publish(window: ShownWindow | null): void
  /**
   * The revision the gateway holds for what the window shows now, once it
   * holds it: after the last `publish` is taken, however many sends that
   * needs. A change an agent asked for is answered with it.
   */
  settled(): Promise<number>
}

/** The changes asked of this window, each answered with what came of it. */
export interface WindowCommandInbox {
  /** Hands each change to `carryOut`, one at a time; the returned function stops. */
  listen(carryOut: (change: WindowChange) => Promise<WindowChangeOutcome>): () => void
}

export interface PublishedOutputs {
  delete(key: ArtifactKey): Promise<void>
}

export type WorkspaceHeldFiles = (
  holder: string,
  file: { readonly digest: string; readonly mimeType: string; readonly size: number },
  signal: AbortSignal,
) => Promise<Blob>

export interface ArtifactSource {
  newest(key: ArtifactKey): Promise<{
    readonly version: ArtifactVersion
    readonly edits: readonly ArtifactThreadEdit[]
    readonly change: number
    readonly editable: boolean
  }>
  comments(
    key: ArtifactKey,
  ): Promise<{ readonly comments: readonly ArtifactComment[]; readonly change: number }>
  comment(
    key: ArtifactKey,
    requestId: string,
    comment: {
      readonly version: number
      readonly anchor?: ArtifactAnchor
      readonly text: string
    },
  ): Promise<ArtifactCommentAnswer>
  reply(
    key: ArtifactKey,
    requestId: string,
    commentId: string,
    text: string,
  ): Promise<ArtifactCommentAnswer>
  resolve(
    key: ArtifactKey,
    requestId: string,
    commentId: string,
    resolved: boolean,
  ): Promise<ArtifactCommentAnswer>
  revise(key: ArtifactKey, commit: SentCommit): Promise<ArtifactRevision>
  library(gatewayId: string, ask: LibraryAsk): Promise<LibraryPage>
  opened(key: ArtifactKey): Promise<void>
}

export interface ArtifactChanges {
  follow(key: ArtifactKey, listener: (change: ArtifactChange) => void): () => void
}

export interface ArtifactDraftStore {
  read(key: ArtifactKey): Promise<StoredDraft | undefined>
  write(draft: StoredDraft): Promise<void>
  remove(key: ArtifactKey): Promise<void>
}

export interface ArtifactDrafts {
  current(key: ArtifactKey): DraftState | undefined
  loaded(key: ArtifactKey): boolean
  follow(key: ArtifactKey, listener: () => void): () => void
  edit(key: ArtifactKey, base: ArtifactBase, text: string): void
  settle(key: ArtifactKey, index: number, choice: "mine" | "theirs"): void
  commit(key: ArtifactKey, cause: ArtifactCommitCause): Promise<ArtifactCommitOutcome>
  discard(key: ArtifactKey): Promise<void>
}

/** Pinned published files kept outside the window's state, between launches. */
export interface RememberedPins {
  read(): readonly OutputPin[]
  write(pins: readonly OutputPin[]): void
}

/** A filter kept outside the window's state, between launches. */
export interface RememberedFilter {
  /** What was chosen last; the overview's default when nothing is kept, or storage refuses. */
  read(): AgentsFilter
  /** Keeps a choice; a refusal to keep it is survivable, and the choice still applies. */
  write(filter: AgentsFilter): void
}
