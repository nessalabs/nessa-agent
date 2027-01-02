import type { TimerPress, ViewPress } from "../../../conversation"
import type { OpenTab } from "../../browser/model/told-pages"
import type { Companion, CompanionToRemove } from "../model/companion"
import type { ChatPlace } from "../model/chat-place"
import type { ChatSetup, SetupAnswer, SetupStep } from "../model/chat-setup"
import type { ChatWork, WorkAnswer, WorkChange } from "../model/chat-work"
import type { QualifiedEntityId } from "../model/gateway-id"
import type { Handover, HandoverAsks, HandoverWish } from "../model/handover"
import type { CloudKind } from "../model/cloud-box"
import type { ChatFate } from "../model/session-lifecycle"
import type { LibraryAsk, LibraryPage } from "../model/artifact-library"
import type { AgentRuntimeStatus } from "@nessa/client/internal"
import type { HeldRuntimes } from "../model/agent-runtimes"
import type { SignInAgent } from "../../../provider-authentication/model/recovery"
import type { OutputPin } from "../model/output-pins"
import type { TerminalEntry } from "../model/terminal"
import type { ModelReceipt, ModelSelection, ModelAttempt } from "../../../chat-core"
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
import type { StageMismatch, WorkspaceFailureReason } from "../model/failure"
import type { ChatAct, ChatActFailure } from "../model/chat-act"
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
import type { StepAgent, StepChange } from "../model/step-agents"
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
  ChangesGlance,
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
import type { ChatBase, ProjectBranches } from "../model/chat-base"
import type { ChatTurns } from "../model/changed-turns"
import type { KeptDraft, KeptDraftChanges, KeptDrafts } from "../model/kept-draft"

export interface OutgoingMessage {
  readonly sessionId: string
  readonly initiator: Initiator
  readonly messageId: string
  readonly text: string
  readonly images?: readonly DraftImage[]
  readonly spoken?: true
  readonly artifact?: ArtifactAsk
  readonly press?: ViewPress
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
  readonly start?: {
    readonly channelId: string
    readonly title: string
    readonly access?: AccessMode
    readonly base?: ChatBase
  }
}

export type WorkspaceUpdate =
  | { readonly kind: "session"; readonly session: SessionSummary }
  | { readonly kind: "sessions"; readonly sessions: readonly SessionSummary[] }
  | {
      readonly kind: "session-removed"
      readonly sessionId: string
      readonly revision: number
    }
  | { readonly kind: "transcript"; readonly transcript: Transcript }
  | { readonly kind: "resync" }
  | {
      readonly kind: "chat-places"
      readonly places: readonly ChatPlace[]
    }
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

export type ApprovalScope = "once" | "always"

export type Initiator = "person" | "agent"

export interface WorkspaceSource {
  index(): Promise<WorkspaceIndex>
  transcript(sessionId: string, freshness?: "fresh"): Promise<Transcript>
  subscribe(listener: (update: WorkspaceUpdate) => void): () => void
  send(message: OutgoingMessage): Promise<void>
  profiles?(sessionId: string, channelId?: string): Promise<ChatProfiles>
  comment?(sessionId: string, text: string): Promise<void>
  startFresh?(sessionId: string): Promise<boolean>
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
  retryReview?(sessionId: string, approvalId: string): void
  chatFate?(sessionId: string): Promise<ChatFate>
  loadEarlier?(sessionId: string, wanted: readonly number[]): Promise<boolean>
  answerQuestion(
    sessionId: string,
    executionId: string,
    questionId: string,
    choices: readonly QuestionChoice[] | null,
    initiator: Initiator,
    key?: string,
  ): Promise<void>
  stop(sessionId: string, initiator: Initiator): Promise<void>
  setModel(
    sessionId: string,
    selection: ModelSelection,
    attempt: ModelAttempt,
    initiator: Initiator,
  ): Promise<ModelReceipt>
  setAccess(sessionId: string, mode: AccessMode, initiator: Initiator): Promise<void>
  setUsageLimitAutoContinue(enabled: boolean, initiator: Initiator): Promise<void>
  setPinned?(sessionId: string, pinned: boolean, initiator: Initiator): Promise<void>
  archive(sessionId: string, initiator: Initiator): Promise<void>
  rename(sessionId: string, title: string, initiator: Initiator): Promise<void>
  setCompanion(
    sessionId: string,
    companion: Companion,
    initiator: Initiator,
  ): Promise<void>
  removeCompanion(
    sessionId: string,
    companion: CompanionToRemove,
    initiator: Initiator,
  ): Promise<void>
  pressTimer(sessionId: string, press: TimerPress, initiator: Initiator): Promise<void>
  fork(sessionId: string, initiator: Initiator): Promise<string>
  startSideChat(sessionId: string, initiator: Initiator): Promise<string>
  delete(sessionId: string, initiator: Initiator): Promise<void>
  markRead(sessionId: string): Promise<void>
  keepFollowing(sessionId: string | null): void
}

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

export function failureReason(error: unknown): WorkspaceFailureReason {
  if (error instanceof WorkspaceSourceError) return error.reason
  console.error("The workspace source failed unexpectedly", error)
  return "unavailable"
}

export function failureStages(error: unknown): StageMismatch | null {
  return error instanceof WorkspaceSourceError &&
    error.reason === "wrong-stage" &&
    error.stages
    ? error.stages
    : null
}

export interface DecisionSource {
  decisions(sessionId: string): Promise<readonly Decision[]>
  pauseAutoPick(sessionId: string, askId: string, paused: boolean): Promise<boolean>
}

export interface DecisionInsightsSource {
  workspaceId?(): string
  read(projectId: string | null): Promise<DecisionInsights>
  rules(projectId: string | null): Promise<ProjectRulesList>
  queue(): HelperQueue
  readQueueAgain(): void
  explain(sessionId: string, askId: string, reason: string): Promise<ReasonAnswer>
  changeRule(projectId: string | null, change: RuleChange): Promise<RuleAnswer>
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

export interface DecisionsCallSource {
  start(): Promise<"started" | "refused" | "unavailable">
  end(): void
  read(): CallState
  subscribe(listener: () => void): () => void
  onAct(handler: (act: CallAct) => CallActAnswer): () => void
  tell(notice: CallNotice): void
}

export interface ChangesSource {
  glance(at: QualifiedEntityId): Promise<ChangesGlance>
  turns(sessionId: string): Promise<ChatTurns>
  read(sessionId: string, turnId: string | null): Promise<ReadAnswer>
  file(
    sessionId: string,
    version: string,
    file: ChangedFile,
    side: Side,
  ): Promise<SideAnswer>
  guide(sessionId: string): Promise<GuideAnswer | null>
}

export interface SetupSource {
  read(sessionId: string): Promise<ChatSetup | null>
  step(sessionId: string, step: SetupStep): Promise<SetupAnswer>
}

export interface WorkSource {
  read(sessionId: string): Promise<ChatWork | null>
  change(sessionId: string, change: WorkChange): Promise<WorkAnswer>
}

export interface SharingSource {
  grants(sessionId: string): Promise<readonly ShareGrant[]>
  choices(): Promise<SharingChoices>
  share(sessionId: string, request: ShareRequest, requestId: string): Promise<number>
  unshare(
    sessionId: string,
    credentialId: string,
    expectedPolicyRevision: number,
    requestId: string,
  ): Promise<void>
}

export class SharingError extends Error {
  readonly reason: SharingFailure

  constructor(reason: SharingFailure) {
    super(`Sharing refused: ${reason}`)
    this.name = "SharingError"
    this.reason = reason
  }
}

export function sharingFailure(error: unknown): SharingFailure {
  if (error instanceof SharingError) return error.reason
  console.error("Sharing failed unexpectedly", error)
  return "unanswered"
}

export interface ChannelSource {
  create(draft: ChannelDraft, requestId: string): Promise<Channel>
  readonly issueSources?: boolean
  setDefaults?(channelId: string, model: ModelRef, requestId: string): Promise<Channel>
  setOwnBranches?(channelId: string, on: boolean, requestId: string): Promise<Channel>
  stepAgents?(channelId: string): Promise<readonly StepAgent[]>
  setStepAgents?(
    channelId: string,
    change: StepChange,
    requestId: string,
  ): Promise<readonly StepAgent[]>
  setHome?(
    channelId: string,
    expectedVersion: number,
    home: { readonly box: string; readonly channel: string } | null,
    requestId: string,
  ): Promise<Channel>
  packFolder?(channelId: string, requestId: string): Promise<FolderPack>
  readPack?(channelId: string, digest: string, offset: number): Promise<Uint8Array>
  readIcon?(channelId: string): Promise<string | null>
  branches?(channelId: string): Promise<ProjectBranches | null>
  ownerChoices?(gatewayId: string): Promise<readonly OwnerOption[]>
  ownerPeople?(gatewayId: string, owner: ChannelOwner): Promise<OwnerPeople>
  transferOwner?(channelId: string, to: ChannelOwner, requestId: string): Promise<void>
  seedFolder?(
    channelId: string,
    piece: FolderPiece,
    requestId: string,
  ): Promise<{ readonly received: number; readonly seeded: boolean }>
}

export interface OwnerPeople {
  readonly people: readonly OwnerPerson[]
  readonly complete: boolean
}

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

export interface ChatPlaces {
  current(): readonly ChatPlace[]
  read(): Promise<readonly ChatPlace[]>
  subscribe(listener: (places: readonly ChatPlace[]) => void): () => void
  move(sessionId: string, boxId: string | null): Promise<string | null>
}

export interface Handovers {
  current(): readonly Handover[]
  read(): Promise<readonly Handover[]>
  subscribe(listener: (handovers: readonly Handover[]) => void): () => void
  readonly asks: {
    look(): Promise<void>
    follow(listener: (asks: HandoverAsks) => void): () => void
  }
  start(sessionId: string, username: string): Promise<string | null>
  end(sessionId: string, wish: HandoverWish): Promise<string | null>
  accept(
    invitationId: string,
    projectId: string | null,
  ): Promise<{ readonly sessionId: string | null; readonly stays: string | null }>
  decline(invitationId: string): Promise<string | null>
}

export type LinkedFolderFailure =
  | "gone"
  | "too-many"
  | "not-a-folder"
  | "not-found"
  | "not-supported"
  | "not-allowed"
  | "unavailable"

export class LinkedFolderError extends Error {
  readonly failure: LinkedFolderFailure
  constructor(failure: LinkedFolderFailure, options?: ErrorOptions) {
    super(`Linked folders: ${failure}`, options)
    this.name = "LinkedFolderError"
    this.failure = failure
  }
}

export interface LinkedFolders {
  list(channelId: string): Promise<readonly string[]>
  link(channelId: string, path: string): Promise<void>
  unlink(channelId: string, path: string): Promise<void>
  answer(askId: string, allow: boolean): Promise<void>
}

export interface CloudPlaces {
  chosen(): Promise<CloudKind>
  connect(
    cloud: CloudKind,
    wanted: () => boolean,
  ): Promise<"connected" | "failed" | "locked" | "not-connected">
  box(cloud: CloudKind): Promise<{ readonly gatewayId: string; readonly boxId: string }>
  reach(gatewayId: string): Promise<void>
  identity(): Promise<string>
}

export class ChannelCreationError extends Error {
  readonly reason: ChannelFailure

  constructor(reason: ChannelFailure) {
    super(`Channel refused: ${reason}`)
    this.name = "ChannelCreationError"
    this.reason = reason
  }
}

export function channelFailure(error: unknown): ChannelFailure {
  if (error instanceof ChannelCreationError) return error.reason
  console.error("Making a channel failed unexpectedly", error)
  return "unavailable"
}

export interface PathPicker {
  home(): Promise<string | null>
  resources(kind: "files" | "folders"): Promise<readonly string[]>
  drops?(watch: PathDropWatch): () => void
}

export interface PathDropWatch {
  dragging(over: boolean): void
  began(drop: string): void
  dropped(drop: string, paths: readonly DroppedPath[], unread: number): void
}

export interface DroppedPath {
  readonly path: string
  readonly kind: ResourceKind
}

export interface KeptDraftStore {
  read(): Promise<readonly KeptDraft[]>
  write(changes: KeptDraftChanges): Promise<void>
}

export interface DraftGateways {
  lasting(gatewayId: string): string
  current(name: string): string | undefined
  standing(name: string): "here" | "gone" | "unknown"
  onChange(listener: () => void): void
}

export interface DraftsRehomed {
  readonly moved: readonly { readonly id: string; readonly gatewayId: string }[]
  readonly gone: readonly string[]
}

export interface DraftWindow {
  held(): KeptDrafts
  returned(drafts: readonly KeptDraft[]): void
  rehomed(change: DraftsRehomed): void
}

export interface DraftKeeper {
  open(window: DraftWindow): void
  keep(): void
}

export interface ChatActs {
  failed(failure: ChatActFailure): void
  asked(act: ChatAct, sessionId: string): void
}

export interface WorkspaceDependencies {
  readonly providerLoginAvailable?: (provider: SignInAgent) => Promise<boolean>
  readonly signInToProvider?: (provider: SignInAgent) => Promise<void>
  readonly workspace: WorkspaceSource
  readonly now: () => number
  readonly newId: () => string
  readonly measure: () => PaneRoom | undefined
  readonly paintedRoom?: () => PaneRoom | undefined
  readonly overviewFilter: RememberedFilter
  readonly outputPins?: RememberedPins
  readonly openTabs?: KeptText
  readonly draftKeeper?: DraftKeeper
  readonly outputs?: PublishedOutputs
  readonly artifacts?: ArtifactSource
  readonly artifactChanges?: ArtifactChanges
  readonly artifactDrafts?: ArtifactDrafts
  readonly liveDocs?: LiveDocs
  readonly pageSandbox?: SandboxOrigin
  readonly questionFlights: QuestionFlights
  readonly chatActs: ChatActs
  readonly sharing?: SharingSource
  readonly windowPublisher?: WindowPublisher
  readonly browserPages?: BrowserPagesShown
  readonly windowCommands?: WindowCommandInbox
  readonly channels?: ChannelSource
  readonly cloudPlaces?: CloudPlaces
  readonly chatPlaces?: ChatPlaces
  readonly handovers?: Handovers
  readonly linkedFolders?: LinkedFolders
  readonly paths?: PathPicker
  readonly terminals?: TerminalSource
  readonly gatewayRegistry?: import("./gateway-registry").GatewayRegistryPort
  readonly activeWorkspace?: import("./active-workspace").ActiveWorkspacePort
}

export type TerminalOpenRequest =
  | { readonly kind: "shell"; readonly channelId?: string }
  | { readonly kind: "run"; readonly conversationId: string; readonly command: string }

export interface TerminalFit {
  readonly cols: number
  readonly rows: number
}

export interface TerminalSource {
  follow(onList: (terminals: readonly TerminalEntry[]) => void): () => void
  open(
    request: TerminalOpenRequest,
    requestId: string,
    fit: TerminalFit,
  ): Promise<TerminalEntry>
  view(terminalId: string): TerminalView
  input(terminalId: string, bytes: Uint8Array): void
  close(terminalId: string): Promise<void>
  rename(terminalId: string, title: string): Promise<void>
}

export interface TerminalView {
  subscribe(listener: (message: TerminalProtocolMessage) => void): () => void
  fit(fit: TerminalFit): void
  focus(fit: TerminalFit): void
  input(bytes: Uint8Array): void
  history(start: number, count: number): void
  release(): void
}

export type TerminalProtocolMessage = { readonly type: string } & Readonly<
  Record<string, unknown>
>

export interface WindowPublisher {
  readonly windowId: string
  publish(window: ShownWindow | null): void
  settled(): Promise<number>
}

export interface BrowserPagesShown {
  show(tabs: readonly OpenTab[]): void
}

export interface WindowCommandInbox {
  listen(carryOut: (change: WindowChange) => Promise<WindowChangeOutcome>): () => void
}

export interface PublishedOutputs {
  delete(key: ArtifactKey): Promise<void>
}

export type WorkspaceHeldFiles = (
  holder: string,
  file: { readonly digest: string; readonly mediaType: string; readonly size: number },
  signal: AbortSignal,
) => Promise<Blob>

export interface ArtifactSource {
  newest(key: ArtifactKey): Promise<{
    readonly version: ArtifactVersion
    readonly named: boolean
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

export interface KeptText {
  read(): string | null
  write(text: string): void
}

export interface RememberedPins {
  read(): readonly OutputPin[]
  write(pins: readonly OutputPin[]): void
}

export interface RememberedFilter {
  read(): AgentsFilter
  write(filter: AgentsFilter): void
}
