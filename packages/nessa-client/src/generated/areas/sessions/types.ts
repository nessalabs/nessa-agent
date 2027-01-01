/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
import type {
  ApprovalMode,
  ApprovalModeChoice,
  ArtifactCommentId,
  ArtifactId,
  ArtifactVersion,
  BudgetPeriod,
  CloudPageId,
  FollowId,
  FollowPlace,
  IssueSource,
  IssueSourceView,
  NativeHooksChoice,
  OwnerAsk,
  PageAccess,
  PageKind,
  RecordScope,
  ScreenMark,
  ScreenSpot,
  SessionAgentExit,
  SessionArtifact,
  SessionPlanProgress,
  SessionQuestionEntry,
  SessionSummary,
  SessionViewCursor,
  WorkOwner,
} from "../shared/types.js"
/** Current invocation status, including unresolved interrupted history. */
export const SessionMessageStatus = {
  Queued: "queued",
  Running: "running",
  Completed: "completed",
  Cancelled: "cancelled",
  Failed: "failed",
  Injected: "injected",
  Unresolved: "unresolved",
} as const
export type SessionMessageStatus =
  (typeof SessionMessageStatus)[keyof typeof SessionMessageStatus]
/** How an admitted input waits for dispatch. */
export const SessionPendingMode = { Queued: "queued", Steering: "steering" } as const
export type SessionPendingMode =
  (typeof SessionPendingMode)[keyof typeof SessionPendingMode]
/** How the gateway accepted or recovered this submission. */
export const SessionDisposition = {
  Queued: "queued",
  Injected: "injected",
  Settled: "settled",
} as const
export type SessionDisposition =
  (typeof SessionDisposition)[keyof typeof SessionDisposition]
/** Current provider attachment state. This is presentation state and grants no operation authority. */
export const SessionLifecyclePhase = {
  Absent: "absent",
  Starting: "starting",
  Attached: "attached",
  Failed: "failed",
} as const
export type SessionLifecyclePhase =
  (typeof SessionLifecyclePhase)[keyof typeof SessionLifecyclePhase]
/** Stable category for a provider attachment failure. agent_unavailable: the gateway does not offer the session's agent right now (see SessionErrorCode agent_unavailable), so it was never started. context_not_restored: the agent refused to reopen the session's saved agent session (it answered session/resume with an error, or offers no resume); and the one new agent session opened in its place failed too; a new message is refused with context_not_restored, and sessions.startFresh goes on in a new agent session. agent_exited: the agent's process ended before it answered initialize; exit says how, and what it printed is in the gateway log only. */
export const SessionStartupFailureCode = {
  Audit: "audit",
  Provider: "provider",
  Storage: "storage",
  Cleanup: "cleanup",
  AgentUnavailable: "agent_unavailable",
  ContextNotRestored: "context_not_restored",
  AgentExited: "agent_exited",
} as const
export type SessionStartupFailureCode =
  (typeof SessionStartupFailureCode)[keyof typeof SessionStartupFailureCode]
/** Bounded presentation of the latest provider attachment failure. It carries no admission or cleanup authority. */
export interface SessionStartupFailure {
  /** Stable failure category. */
  code: SessionStartupFailureCode
  /** Bounded diagnostic suitable for display, at most 2048 UTF-8 bytes. `x-utf8MaxBytes` is the authoritative byte bound; `maxLength` is a coarse code-point bound. */
  message: string
  /** How the agent's process ended. Present exactly when code is agent_exited. */
  exit?: SessionAgentExit
}
/** Bounded late failure to acknowledge mandatory attachment audit evidence. It carries no lifecycle authority. */
export interface SessionAttachmentEvidenceFailure {
  /** Mandatory attachment audit was not acknowledged. */
  code: "audit"
  /** Bounded diagnostic suitable for display, at most 2048 UTF-8 bytes. `x-utf8MaxBytes` is the authoritative byte bound; `maxLength` is a coarse code-point bound. */
  message: string
}
/** Current provider attachment lifecycle for this session. */
export interface SessionLifecycle {
  /** Current provider attachment phase. */
  phase: SessionLifecyclePhase
  /** Present exactly when phase is failed. */
  failure?: SessionStartupFailure
  /** Late mandatory attachment-audit failure retained independently of the current phase. It grants no lifecycle authority. */
  evidenceFailure?: SessionAttachmentEvidenceFailure
}
/** Whether Nessa can deliver a deny choice offered by a provider permission review. */
export const PermissionDenialSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForOfferedPermissionReviews: "supported_for_offered_permission_reviews",
} as const
export type PermissionDenialSupport =
  (typeof PermissionDenialSupport)[keyof typeof PermissionDenialSupport]
/** Whether suppression of user-configured provider hooks has been verified. */
export const NativeHookSuppressionSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForUserConfiguredHooks: "supported_for_user_configured_hooks",
} as const
export type NativeHookSuppressionSupport =
  (typeof NativeHookSuppressionSupport)[keyof typeof NativeHookSuppressionSupport]
/** Whether Nessa reports provider compaction with invocation correlation. */
export const CompactionReportingSupport = {
  UnsupportedNotImplemented: "unsupported_not_implemented",
  SupportedWithInvocationCorrelation: "supported_with_invocation_correlation",
} as const
export type CompactionReportingSupport =
  (typeof CompactionReportingSupport)[keyof typeof CompactionReportingSupport]
/** Whether Nessa reports a provider model switch after validation. */
export const ModelSwitchReportingSupport = {
  UnsupportedNotImplemented: "unsupported_not_implemented",
  SupportedAfterValidatedSwitch: "supported_after_validated_switch",
} as const
export type ModelSwitchReportingSupport =
  (typeof ModelSwitchReportingSupport)[keyof typeof ModelSwitchReportingSupport]
/** Whether a review can be deferred for a later answer. unsupported means this provider cannot defer. unsupported_not_implemented means Nessa has not built deferral for a provider that might. */
export const PermissionDeferralSupport = {
  UnsupportedNotImplemented: "unsupported_not_implemented",
  Unsupported: "unsupported",
  SupportedWithNonterminalOutcome: "supported_with_nonterminal_outcome",
} as const
export type PermissionDeferralSupport =
  (typeof PermissionDeferralSupport)[keyof typeof PermissionDeferralSupport]
/** Whether the provider binding forwards one correlated elicitation round trip. */
export const ElicitationForwardingSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedWithCorrelatedRoundTrip: "supported_with_correlated_round_trip",
} as const
export type ElicitationForwardingSupport =
  (typeof ElicitationForwardingSupport)[keyof typeof ElicitationForwardingSupport]
/** Whether a configured Nessa policy can deny a tool held at a permission gate. */
export const PreToolPolicySupport = {
  Unknown: "unknown",
  UnsupportedNotImplemented: "unsupported_not_implemented",
  SupportedAtPermissionGate: "supported_at_permission_gate",
} as const
export type PreToolPolicySupport =
  (typeof PreToolPolicySupport)[keyof typeof PreToolPolicySupport]
/** Whether a Nessa policy can end its correlated current invocation. */
export const PolicyEndTurnSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForCurrentInvocation: "supported_for_current_invocation",
} as const
export type PolicyEndTurnSupport =
  (typeof PolicyEndTurnSupport)[keyof typeof PolicyEndTurnSupport]
/** Whether a Nessa policy can close its correlated provider session. */
export const PolicyCloseAgentSessionSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedForSession: "supported_for_session",
} as const
export type PolicyCloseAgentSessionSupport =
  (typeof PolicyCloseAgentSessionSupport)[keyof typeof PolicyCloseAgentSessionSupport]
/** Whether the negotiated agent can ask and receive a correlated answer through Nessa. */
export const IncomingElicitationSupport = {
  Unknown: "unknown",
  Unsupported: "unsupported",
  SupportedWithCorrelatedRoundTrip: "supported_with_correlated_round_trip",
} as const
export type IncomingElicitationSupport =
  (typeof IncomingElicitationSupport)[keyof typeof IncomingElicitationSupport]
/** Scoped provider transport facts and effective Nessa policy integration support. */
export interface SessionAgentFeatures {
  /** Scoped delivery support for a rejecting option offered by a provider review. */
  permissionDenial: PermissionDenialSupport
  /** Verified suppression state for user-configured provider hooks. */
  nativeHookSuppression: NativeHookSuppressionSupport
  /** The hooks choice this session was started with. When on, hooks can approve, deny, or change a tool call and its result without Nessa asking, and can run commands when the agent starts. For Claude, on also applies the repo's .claude settings, including its allow rules and startup hooks. */
  nativeHooks: NativeHooksChoice
  /** Effective Nessa support for correlated compaction reporting. */
  compactionReporting: CompactionReportingSupport
  /** Effective Nessa support for validated model-switch reporting. */
  modelSwitchReporting: ModelSwitchReportingSupport
  /** Effective Nessa support for an explicit nonterminal permission defer outcome. */
  permissionDeferral: PermissionDeferralSupport
  /** Provider forwarding support for a correlated elicitation round trip. */
  elicitationForwarding: ElicitationForwardingSupport
  /** Effective Nessa support for enforcing configured policy before a held tool runs. */
  preToolPolicy: PreToolPolicySupport
  /** Effective Nessa support for ending a current invocation from policy. */
  policyEndTurn: PolicyEndTurnSupport
  /** Effective Nessa support for closing a provider session from policy. */
  policyCloseAgentSession: PolicyCloseAgentSessionSupport
  /** Effective Nessa support for receiving and resolving incoming elicitation. */
  incomingElicitation: IncomingElicitationSupport
}
/** Operations supported by this configured agent. */
export interface SessionCapabilities {
  /** Can queue input at invocation boundaries. */
  queue: boolean
  /** Can submit supported steering input. */
  steer: boolean
  /** Can restore the provider context. */
  resume: boolean
  /** Can review provider permission requests. */
  permissions: boolean
  /** The connected agent advertised image input. False until an agent has been opened, and whenever it advertised none. */
  imageInput: boolean
  /** Scoped transport and effective application support for agent features. */
  agentFeatures: SessionAgentFeatures
}
/** One uploaded image a message refers to. The bytes travel on the upload path, never in a socket message. */
export interface ImageAttachment {
  /** SHA-256 of the image bytes: `sha256:` and 64 lowercase hexadecimal digits. */
  digest: string
  /** Image encoding. */
  mediaType: "image/png" | "image/jpeg" | "image/gif" | "image/webp"
  /** Image length in bytes, at most 5 MiB. */
  size: number
}
/** One original stored file input. Placement is resolved where the agent executes; the original reference is retained for retries and restoration. */
export interface UploadedFileAttachment {
  /** SHA-256 of the bytes to be uploaded; the upload is refused unless the received bytes hash to it. */
  digest: string
  /** Declared lowercase media type without parameters. Storage accepts any; what a message may refer to is narrower. */
  mediaType: string
  /** Exact length in bytes, at most 64 MiB, which admits a camera RAW file; the upload is refused unless it is exactly this long. */
  size: number
  /** Original filename, at most 255 UTF-8 bytes. No separators or control characters; not a destination path. */
  name: string
}
/** One file a message points the agent at. The gateway, the agent and the panel run on one machine, so the path travels and the bytes never do; the agent opens the file itself, with the reader's approval, or does not open it at all. */
export interface LinkedFile {
  /** Absolute path on the machine the gateway runs on, at most 4096 UTF-8 bytes (`x-utf8MaxBytes`; the `maxLength` beside it counts code points and is only a coarse upper bound, since a path within the byte limit always has fewer code points than bytes). Every component below the root is a name: no control character (C0 or C1), none empty, and none `.` or `..`. A component that is empty or a dot does not survive being written as a URI, which would make the link name a different path; a control character makes a path nobody can be shown before they approve the read. Nothing here is a rule about markdown — the gateway hands the path to the agent inside a link and encodes both halves of it down to an allowlist, so a bracket or a backslash in a name is the encoder's business and not the caller's. */
  path: string
}
/** Ask to upload one file into a session. Repeating it for bytes the session already holds needs no upload. */
export interface AttachmentsBeginUploadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** SHA-256 of the bytes to be uploaded; the upload is refused unless the received bytes hash to it. */
  digest: string
  /** Declared lowercase media type without parameters. Storage accepts any; what a message may refer to is narrower. */
  mediaType: string
  /** Exact length in bytes, at most 64 MiB, which admits a camera RAW file; the upload is refused unless it is exactly this long. */
  size: number
}
/** A message the person wrote in the chat an agent sent from, copied word for word by the gateway when the agent attached it to its own message. */
export interface SessionPersonWords {
  /** The turn the person wrote it in, in the sending agent's chat. */
  turnId: string
  /** The person's words. Shortened only where the turn says it is clipped. */
  text: string
}
/** An artifact a message asks the agent about (Ask agent): stored with the turn and given to the agent each time the turn's prompt is built, never copied into the message's text. */
export interface SessionArtifactReference {
  /** The artifact. */
  artifactId: ArtifactId
  /** The version the person was looking at. */
  version: ArtifactVersion
  /** The text selected in it, when the person asked about a passage. */
  quote?: string
  /** The comment thread asked about, when the person asked from one. */
  commentId?: ArtifactCommentId
}
/** Identity of one listing of a change: lowercase hex SHA-256 of root, the repository fields, truncated, and the sorted (path, oldPath, status, oldMode, newMode, oldBlob, newBlob) rows, plus (size, mtime) for files too large to hash. Two listings with the same version are the same answer apart from paging. Versions are hashes, so they say nothing about which listing is newer. */
export type ChangesVersion = string
/** Path of the file relative to the repository root, with / between folders, as git names it: no leading or trailing /, no empty, . or .. segment. A file whose path is over 1,024 bytes, is not UTF-8, or holds a backslash is not listed and makes the listing truncated. */
export type ChangesPath = string
/** How one file differs from the base. added: not in the base (an untracked file included). modified: contents, type or mode changed, or a path git deletes from the index that is still on disk. deleted: in the base and gone. renamed: a tracked file git paired with a base file at 50% similarity or more; an unstaged move of a file is a delete and an add. submodule: a gitlink on either side (added, deleted, changed or moved), or an untracked nested repository; it has no text. */
export const ChangedStatus = {
  Added: "added",
  Modified: "modified",
  Deleted: "deleted",
  Renamed: "renamed",
  Submodule: "submodule",
} as const
export type ChangedStatus = (typeof ChangedStatus)[keyof typeof ChangedStatus]
/** Why the gateway refused a changes method. invalid_request: a value the method cannot take, or one that does not fit the listing it names: a page offset at or past its last row, a changes.readFile row that is not in that listing, a side the row does not have, or an offset at or past the side's size. session_not_found: no session by that id for this caller. not_a_repository: the session's folder is not in a git repository on this machine (elsewhere, missing, or not a repository); changes.list says which as its state. changes_git_unavailable: git 2.44 or newer is not installed where the folder is. changes_git_failed: git exited with an error; the message beside the code is git's first line of stderr. revision_moved: the guide's version is not the current listing's; the message names the current version. guide_unknown_path: a path the guide names is not a file of that version. guide_incomplete: a listed file is in no part and no group, and smaller has no rest; the message names at most 20 of them. guide_parts_out_of_range: fewer than 1 or more than 6 core parts. guide_bad_range: a line range ends before it starts, is outside its file (the old side for a deleted file), or points into a side over 524,288 bytes, the changes.readFile limit, which the app cannot read as text. The checks run in this order: revision_moved, guide_unknown_path, guide_incomplete, guide_parts_out_of_range, guide_bad_range, guide_bad_sequence, guide_too_large. guide_bad_sequence: a sequence step names an actor the sequence does not declare. guide_too_large: the changes.getGuide answer that would carry the guide is over 61,440 bytes as JSON, so it could not be read back in one frame. */
export const ChangesErrorCode = {
  InvalidRequest: "invalid_request",
  SessionNotFound: "session_not_found",
  NotARepository: "not_a_repository",
  ChangesGitUnavailable: "changes_git_unavailable",
  ChangesGitFailed: "changes_git_failed",
  RevisionMoved: "revision_moved",
  GuideUnknownPath: "guide_unknown_path",
  GuideIncomplete: "guide_incomplete",
  GuidePartsOutOfRange: "guide_parts_out_of_range",
  GuideBadRange: "guide_bad_range",
  GuideBadSequence: "guide_bad_sequence",
  GuideTooLarge: "guide_too_large",
} as const
export type ChangesErrorCode = (typeof ChangesErrorCode)[keyof typeof ChangesErrorCode]
/** Where a file or folder is, from the project's own folder, with / between parts. */
export type ProjectFilePath = string
/** One file or folder of a project's folder. */
export interface ProjectFile {
  /** Where it is, from the project's own folder. */
  path: ProjectFilePath
  /** What it is. A link counts as what it leads to, and is left out when that is outside the project. */
  kind: "folder" | "file"
  /** A file's bytes. Absent for a folder and for a deleted file. */
  size?: number
  /** How it differs from the base the project's changes are measured from, as changes.list tells it; for a folder, modified when something in it does. A renamed file is added under its new name and deleted under its old one. Absent when it doesn't differ, when the folder is in no git repository, when the changes could not be read in 5 seconds, and for a file past the ones changes.list tells of. */
  change?: "added" | "modified" | "deleted"
}
/** List one folder of a project (projectFiles.list). */
export interface ProjectFilesListParams {
  /** The project whose folder is read. */
  projectId: string
  /** The folder, from the project's own folder; empty for that folder itself. */
  path: string
  /** The cursor an earlier page of this folder returned as next. */
  after?: string
}
/** One page of a folder: folders first, then files, each in the order of their names whatever their case. What git ignores there, .git, and names that are not UTF-8 or hold a backslash are left out. Without git 2.44 or newer nothing is known to be ignored. */
export interface ProjectFilesListResult {
  /** This page's files and folders, as many as fit one frame. */
  items: ProjectFile[]
  /** Present when more follows: send it back as after for the next page. */
  next?: string
}
/** Look for files of a project by name and by text (projectFiles.search). */
export interface ProjectFilesSearchParams {
  /** The project whose folder is searched. */
  projectId: string
  /** One to sixteen words, whatever their case. A file is found by its path, or by one of its lines, when that holds all of them. */
  words: string
}
/** One place a search found. */
export interface ProjectFileMatch {
  /** The file. */
  path: ProjectFilePath
  /** The line the words are on. Absent when the file was found by its path. */
  line?: number
  /** That line without the spaces around it; of a long one, the part around the first word. Present exactly when line is. */
  text?: string
}
/** What a search found: at most 100 files by their path, the best names first, then lines, at most 20 of one file. */
export interface ProjectFilesSearchResult {
  /** The places found. What git ignores is not looked at. */
  items: ProjectFileMatch[]
  /** There may be more: a limit was reached, the search was stopped after 10 seconds, or git is missing, so that only names were looked at. */
  truncated: boolean
}
/** Read one range of a file of a project (projectFiles.read). A reader asks the ranges in order from offset 0 until size, and starts again when version changes. */
export interface ProjectFilesReadParams {
  /** The project the file is in. */
  projectId: string
  /** The file, from the project's own folder. */
  path: string
  /** First byte of the range. At or past the end answers no bytes. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the file. */
  maxBytes: number
}
/** One range of a file. Any file inside the project's folder can be read, an ignored one too, except what is in .git. */
export interface ProjectFilesReadResult {
  /** ready: the range is here. binary: the file has a NUL among its first 8,000 bytes, and no bytes are told. missing: there is no such file in the project's folder; a folder, a path that leaves the folder, and a link that leads out of it are missing too. */
  state: "ready" | "binary" | "missing"
  /** Bytes in the whole file; 0 when missing. */
  size: number
  /** First byte of this range, as asked. */
  offset: number
  /** Another value means the file was changed between two reads. Empty when missing. */
  version: string
  /** The range's bytes, base64 with padding. Present exactly when ready. */
  data?: string
}
/** Read where a project's folder stands in git (projectFiles.getBranch). */
export interface ProjectFilesGetBranchParams {
  /** The project. */
  projectId: string
}
/** The branch of a project's folder and its repository on GitHub. Both are absent when the folder is in no git repository. */
export interface ProjectFilesGetBranchResult {
  /** The branch that is checked out. Absent when none is. */
  branch?: string
  /** Its GitHub repository as owner/name: of the branch's remote, else of origin, else of the first remote on github.com. */
  repository?: string
}
/** List the branches of a project's repository on this gateway's machine (projects.listBranches). */
export interface ProjectsListBranchesParams {
  /** The project. */
  projectId: string
}
/** The local branches of the repository a project's folder is in. */
export interface ProjectsListBranchesResult {
  /** The branch that is checked out first, then the one with the newest commit first. */
  items: string[]
  /** The branch that is checked out, which is also the first item. Absent when none is, and before its first commit. */
  current?: string
  /** There are more branches than were told. */
  truncated: boolean
}
/** Why the gateway refused to read a project's folder; nothing changed. project_not_found: the caller has no such project. path_not_found: the project's folder has no such folder in it, is itself missing on this machine, or the path leaves it, by .., by being absolute or through a link. not_a_folder: the path names a file. not_a_repository: the project's folder is missing or in no git repository. */
export const ProjectFileErrorCode = {
  ProjectNotFound: "project_not_found",
  PathNotFound: "path_not_found",
  NotAFolder: "not_a_folder",
  NotARepository: "not_a_repository",
} as const
export type ProjectFileErrorCode =
  (typeof ProjectFileErrorCode)[keyof typeof ProjectFileErrorCode]
/** What to fix, beside the code of a refused changes method. */
export interface ChangesErrorDetails {
  /** What went wrong, in a sentence for a person or an agent. For changes_git_failed, git's first line of stderr. */
  message: string
}
/** Read the change in the repository that holds a session's folder: every file that differs between the merge base and the working tree, one page at a time. Without page, git lists the change afresh, the gateway keeps that listing, and its first page is answered. With page, the next rows are answered from the kept listing with that version and the session's current root, or moved when the gateway keeps no such listing. Owner only. */
export interface ChangesListParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Absent for a fresh listing. Later pages name the version and the next offset the previous page answered. */
  page?: ChangesReadPage
}
/** Where a later page of one listing starts. */
export interface ChangesReadPage {
  /** The listing's version, as its first page answered it. */
  version: ChangesVersion
  /** Index of the first row to answer: the next the previous page answered. */
  offset: number
}
/** The repository the change is in, and what it is compared with. */
export interface ChangesRepository {
  /** The repository folder's name. */
  name: string
  /** The checked-out branch, or null when HEAD is detached. */
  branch: string | null
  /** The ref the base was found from (for a chat with its own worktree the branch its work goes to, else refs/remotes/origin/HEAD, origin/main, origin/master, main or master, the first that exists), or null when none exists or HEAD is unborn. */
  baseRef: string | null
  /** What the change is compared with: the merge base of HEAD and baseRef, or for a chat with its own worktree where its work starts, a commit or a tree. Null when the change is compared with the empty tree. */
  baseCommit: string | null
  /** Its GitHub repository as owner/name: of the branch's remote, else of origin, else of the first remote on github.com, or null when none is there. */
  github: string | null
}
/** One file of the change. A path appears at most once in a listing: when git deletes a path from the index and the same path is untracked on disk, the two are one modified row, its old side from the base and its new side from disk. */
export interface ChangedFile {
  /** Where the file is now, or was for a deleted file. */
  path: ChangesPath
  /** Where a renamed file, or a moved submodule, was; null for every other file. */
  oldPath: string | null
  /** How the file differs from the base. */
  status: ChangedStatus
  /** Lines added. 0 for binary, submodule and too-large files. */
  additions: number
  /** Lines removed. 0 for binary, submodule and too-large files. */
  deletions: number
  /** git's binary guess for the file (a NUL byte in either side, as git diff --numstat reports it; for an untracked file, the same guess over its bytes). A file not marked binary can still be answered binary by changes.readFile when a side is not UTF-8. */
  binary: boolean
  /** Git blob id of the working-tree bytes (of the link text for a symlink; the nested HEAD commit for a submodule). Null for a deleted file, a deleted submodule, a nested repository with no commit yet, and an untracked working-tree side over 1 MiB, which carries largeStamp instead. */
  newBlob: string | null
  /** Git blob id in the base (the gitlink's commit for a submodule). Null for an added file, and for a submodule that is not in the base. */
  oldBlob: string | null
  /** For a file over 1 MiB whose working-tree side is untracked, which is not hashed (an added file, or a modified row a path deleted from the index but still on disk became): its size in bytes and modification time in nanoseconds since the epoch, as size:mtime. Null for every other file. It stands in for newBlob wherever the file's contents must be identified (the version, reviewed marks). */
  largeStamp: string | null
}
/** Sums over every listed file of the listing, not only this page. */
export interface ChangesTotals {
  /** Files listed. */
  files: number
  /** Lines added. */
  additions: number
  /** Lines removed. */
  deletions: number
}
/** One page of the change as it stands. ready: the folder is in a git repository and the rest is present. moved: the gateway no longer keeps a listing with the version asked for; read again without page. notRepository: the folder is not in one. elsewhere: the session's folder is on another machine. folderMissing: the folder no longer exists. Only ready carries anything else. The gateway ends a page before its JSON would pass 61,440 bytes, and every page holds at least one row unless the listing is empty. */
export interface ChangesListResult {
  /** Whether there is a change to show. */
  state: "ready" | "moved" | "notRepository" | "elsewhere" | "folderMissing"
  /** This listing's version. Present exactly when ready. */
  version?: ChangesVersion
  /** Absolute path of the repository's top folder (git rev-parse --show-toplevel). Every path is relative to it, and guides and reviewed marks are kept by it. Present exactly when ready. */
  root?: string
  /** The repository and its base. Present exactly when ready. */
  repository?: ChangesRepository
  /** This page's rows, in path order: at most 256, and a whole listing holds at most 2,000 files, of them at most 500 untracked. Present exactly when ready. */
  items?: ChangedFile[]
  /** Index in the listing of this page's first row. Present exactly when ready. */
  offset?: number
  /** Index of the first row of the next page; absent when this page ends the listing, or when the state is not ready. */
  next?: number
  /** Sums over files. Present exactly when ready. */
  totals?: ChangesTotals
  /** Not every changed file is listed: more than 2,000 changed, more than 500 untracked, or a path is over 1,024 bytes, not UTF-8, or holds a backslash. Present exactly when ready. */
  truncated?: boolean
}
/** Read one range of one side of a file of a kept listing, to show its diff. version, path, oldBlob and newBlob name a row of that listing, which must be for the session's current root, and the gateway answers from the row it keeps, not from what the request says. A reader asks the ranges in order from offset 0 and joins them; every range is checked against the row, so the joined bytes are one side's bytes. */
export interface ChangesReadFileParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The listing the file is shown in. */
  version: ChangesVersion
  /** The file, as the listing names it. */
  path: ChangesPath
  /** old: the base side, read by oldBlob. new: the working tree, read from path and checked against newBlob. */
  side: "old" | "new"
  /** The listing's oldBlob for the file. */
  oldBlob: string | null
  /** The listing's newBlob for the file. */
  newBlob: string | null
  /** First byte of the range; 0 for the first range, and less than the side's size after it. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the side. */
  maxBytes: number
}
/** One range of one side of a file. The new side's identity is checked first: if the file on disk no longer hashes to the row's newBlob (or no longer has its size:mtime stamp), the answer is changed and nothing else is said about it. Only a side that matches is answered ready, binary or tooLarge. ready: the side is UTF-8 text and the range is here. binary: the side is not UTF-8 text, or the row is a submodule, which is answered from the kept row with no identity check. tooLarge: the side is over limit bytes. changed: read the listing again. missing: the old side's blob is no longer in the repository; the view says so and does not ask again for this version. moved: the gateway no longer keeps the listing; read it again. */
export interface ChangesReadFileResult {
  /** Whether the range is here. */
  state: "ready" | "binary" | "tooLarge" | "changed" | "missing" | "moved"
  /** Bytes in the whole side. Present exactly when ready. */
  size?: number
  /** First byte of this range, as asked. Present exactly when ready. */
  offset?: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, fewer only when the side ends first, and empty for an empty side. Present exactly when ready. */
  data?: string
  /** The most bytes one side may have. Present exactly when tooLarge. */
  limit?: 524288
}
/** A range of lines, 1-based and inclusive. */
export interface FileLines {
  /** First line. */
  start: number
  /** Last line, not before start; a range that ends before it starts is refused as guide_bad_range. */
  end: number
}
/** A file of the change, and optionally the lines a reader should look at. */
export interface FileRef {
  /** A file of the guide's version. */
  path: ChangesPath
  /** Lines in the new side (the old side for a deleted file). Absent: the whole file. */
  lines?: FileLines
}
/** One participant of a sequence diagram. */
export interface SequenceActor {
  /** Name steps use for it. */
  id: string
  /** What the diagram shows. */
  label: string
  /** The change adds or removes this participant. Absent: it is in both. */
  mark?: "new" | "removed"
}
/** One message of a sequence diagram. */
export interface SequenceStep {
  /** The sender's id. */
  from: string
  /** The receiver's id. */
  to: string
  /** What is sent. */
  label: string
  /** Drawn as a reply. Absent: false. */
  reply?: boolean
}
/** A sequence diagram: participants in order, then steps in order. */
export interface Sequence {
  /** Participants, left to right. */
  actors: SequenceActor[]
  /** Messages, top to bottom. Each names declared actors. */
  steps: SequenceStep[]
}
/** How the change moves the flow: before and after diagrams, or a sentence saying the flow did not change. Either before and after are both present, or unchanged is. */
export interface ChangeFlow {
  /** The flow before the change. */
  before?: Sequence
  /** The flow after the change. */
  after?: Sequence
  /** Why there is no flow to compare. */
  unchanged?: string
}
/** What the change is, for the Overview. */
export interface ChangeOverview {
  /** The change in one line. */
  title: string
  /** Plain-text summary. */
  summary: string
  /** The points a reviewer should know. */
  points: string[]
  /** The flow before and after. */
  flow: ChangeFlow
}
/** One step of the story: what it does, and the files that do it. */
export interface GuidePart {
  /** The part in one line. */
  title: string
  /** Plain-text explanation. */
  body: string
  /** The files of this part, in reading order. */
  files: FileRef[]
}
/** Smaller changes under one label. */
export interface ChangeSmallerGroup {
  /** What these files have in common. */
  label: string
  /** The files. */
  files: FileRef[]
}
/** Every listed file no part or group names, so a guide for a change of hundreds of files still reads back in one frame. */
export interface ChangeSmallerRest {
  /** What to call the rest, for example Other files. */
  label: string
}
/** Files outside the core parts, shown last as Smaller changes. */
export interface ChangeSmaller {
  /** Plain-text summary. */
  summary: string
  /** Groups, in order. At least one unless rest is present. */
  groups: ChangeSmallerGroup[]
  /** Optional catch-all: when present, every listed file that no part or group names belongs here, and the guide is complete without naming them. The app lists those files under its label in path order, after the named groups. */
  rest?: ChangeSmallerRest
}
/** The agent's explanation of a change, written for one version. Every listed file is in at least one part or group, or covered by smaller.rest. The gateway refuses a guide whose changes.getGuide answer would pass 61,440 bytes of JSON (guide_too_large), so it is always read back in one frame. */
export interface ChangeGuide {
  /** What the change is. */
  overview: ChangeOverview
  /** The core parts, in reading order. The gateway's check (guide_parts_out_of_range) owns the 1 to 6 rule; 64 only bounds the payload. */
  parts: GuidePart[]
  /** Smaller changes. Absent: none. */
  smaller?: ChangeSmaller
}
/** Read the guide stored for the repository that holds a session's folder. */
export interface ChangesGetGuideParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Read the guide an agent wrote for a pull request. */
export interface PullGuidesGetParams {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Pull request number within its repository. */
  number: number
  /** The head commit of the files the reader shows. */
  head: string
  /** The branch the pull request is compared with. */
  base: string
}
/** The latest guide written for a pull request. It is kept on this machine and is never sent to GitHub. */
export interface PullGuidesGetResult {
  /** The guide; left out when none was written. */
  guide?: ChangeGuide
  /** Whether the guide was written for the head commit and the base branch asked about. False when there is no guide. */
  current: boolean
}
/** The repository that holds the session's folder now, and the latest guide written for it with the version it was written for. root is absent when the folder is not in a git repository on this machine; guide and version are both present or both absent, and only with root. Whether the guide is current is the reader's comparison with the listing it shows, for the same root. */
export interface ChangesGetGuideResult {
  /** Absolute path of the repository's top folder, as changes.list names it. A reader applies the guide only to the listing of this root. */
  root?: string
  /** The guide. */
  guide?: ChangeGuide
  /** The listing it was written for. */
  version?: ChangesVersion
}
/** Store a guide for the repository that holds a session's folder. It replaces the one stored before. */
export interface ChangesSetGuideParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The listing it was written for; must be the current one. */
  ifVersion: ChangesVersion
  /** The guide. */
  guide: ChangeGuide
}
/** The guide is stored. */
export interface ChangesSetGuideResult {
  /** The repository the guide is stored for. */
  root: string
  /** The version it was stored for. */
  version: ChangesVersion
}
/** Either the session already holds this upload, with the reference a message uses for it, or a single-use ticket to upload it. A successful `PUT /attachments` answers with the same reference shape. */
export interface AttachmentsBeginUploadResult {
  /** The action this answers. */
  requestId: string
  /** `stored` needs nothing further; `upload_required` carries a ticket. */
  state: "stored" | "upload_required"
  /** Secret single-use upload ticket, sent as the `x-nessa-upload-ticket` header of one `PUT /attachments`. Null when stored. Do not log it. */
  ticket: string | null
  /** Unix milliseconds after which the ticket is refused. Null when stored. */
  expiresAtMs: number | null
  /** When stored: digest of what the session holds, which is what a message refers to. The gateway may have converted or compressed the upload, so this can differ from the uploaded digest. Null when an upload is required. */
  digest: string | null
  /** When stored: media type of what the session holds. Null when an upload is required. */
  mediaType: string | null
  /** When stored: length in bytes of what the session holds. Null when an upload is required. */
  size: number | null
}
/** Send one piece of an upload over the connection itself, for a surface that cannot reach `PUT /attachments`, such as a phone over its native link. Pieces go in order, one at a time, each starting where the last ended: the piece at offset 0 starts the upload, and the one marked `last` ends it and answers with what the session now keeps. As with `PUT /attachments`, the ticket is the whole authority and the first piece spends it. An upload whose pieces stop for longer than the upload deadline is refused. A refused piece ends its upload: begin again for a new ticket. */
export interface AttachmentsWriteUploadParams {
  /** The secret single-use ticket `attachments.beginUpload` answered with. Do not log it. */
  ticket: string
  /** First byte of this piece: 0 for the first, then the bytes of every piece before it. */
  offset: number
  /** This piece's bytes, standard base64 with padding: at most 32768 bytes. Only a last piece may be empty. */
  data: string
  /** Whether this piece ends the upload. Its answer carries the stored file. */
  last: boolean
}
/** How much of the upload the gateway has taken, and after the last piece the file the session now keeps, which is what `sessions.send` refers to. As with `PUT /attachments`, for an image that is the normalized image, so its digest, type and size can differ from what was sent. */
export interface AttachmentsWriteUploadResult {
  /** Bytes taken so far: where the next piece starts. */
  received: number
  /** After the last piece: digest of what the session holds. Null before it. */
  digest: string | null
  /** After the last piece: media type of what the session holds. Null before it. */
  mediaType: string | null
  /** After the last piece: length in bytes of what the session holds. Null before it. */
  size: number | null
}
/** A provider usage limit on a failed turn. resetsAtMs is present only for a timed reset whose instant parsed. autoResuming is present only when this gateway has accepted a one-shot continuation for the turn. */
export interface SessionUsageLimit {
  /** The harness that reported the limit. Agents that report no usage limits are not values. */
  provider: "claude" | "codex" | "antigravity"
  /** How the limit can end. timed_reset carries resetsAtMs. user_action needs the person and never carries a reset. unknown is a usage limit with no trustworthy reset. */
  recovery: "timed_reset" | "user_action" | "unknown"
  /** Absolute Unix milliseconds when a timed reset ends, kept only inside 2024-01-01 through 2100-01-01 UTC. */
  resetsAtMs?: number
  /** True only when a continuation for this turn is scheduled or being delivered and the gateway preference is on. */
  autoResuming?: boolean
  /** The plan of the account that hit the limit, as the agent reported it (AGENT-021). */
  planName?: string
  /** Where the person can upgrade that plan: an https URL with a host, printable ASCII only. This pattern is the one rule; the SDK's AccountPlan::upgrade_url_kept matches it (cases in protocol/product/samples/upgrade-urls.json). Present only with planName. */
  upgradeUrl?: string
}
/** One bounded session turn; omitted older text is indicated by the enclosing truncated flag. */
export interface SessionMessage {
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Where this turn sits in the session's history: how many turns came before it. A client lays out turns it has not read yet by it. */
  turn: number
  /** User input text, whole; empty for a message of images alone. Its only bound is the frame's. */
  userText: string
  /** Sent again for the person after a restart or a failure cut its first try short. userText is still the person's own words, never the notice the agent was given. Absent for a first try. */
  retried?: boolean
  /** The turnId of the turn this one carries on, for a turn the gateway sent again. A person's view folds the chain into one message. Absent for a first try. */
  resumedFrom?: string
  /** How many tries came before this one in its chain, read from its own identity, for a turn the gateway sent again (with resumedFrom). A view that lists only part of a chain still counts its tries. Absent for a first try. */
  resumeAttempt?: number
  /** True when this turn ended and the gateway's retry loop will send it again by itself: its history still owes the work, its chain has a try left, and the loop has not left it to the next opening. Absent otherwise. */
  retryOwed?: boolean
  /** True when the host stopped this turn before the agent was given its words, no earlier try of its chain gave them either, and a newer message or a usage limit left it behind, so nothing will send it. Never with retryOwed, or when it was stopped or declined while it was still owed. Absent otherwise. */
  notSent?: boolean
  /** When the gateway's next failure retry for this session is due, in Unix milliseconds, on the message whose retry is owed. Absent when no retry is scheduled, as after a restart until the gateway reopens the session. */
  retryAtMs?: number
  /** Images the user sent with this turn, in attachment order. */
  attachments: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Files the user pointed this turn at, in attachment order. No bytes were ever carried for them. */
  files: LinkedFile[]
  /** The artifact the person asked the agent about with this turn (Ask agent), as sent. Absent when it named none. */
  artifact?: SessionArtifactReference
  /** The button of a view this message pressed. */
  press?: SessionViewPress
  /** What the person wrote in the sending agent's chat, attached to this message by the agent that wrote it. Absent when it attached nothing. */
  personWords?: SessionPersonWords[]
  /** The app that wrote this turn on the person's behalf; absent when the person wrote it. */
  mcpApp?: SessionMessageMcpApp
  /** The verified source turn whose agent wrote this input; absent for a person or app. */
  agent?: SessionAgentSource
  /** The installed plugin that wrote this input, by its app id. Absent when none did. */
  plugin?: string
  /** Current invocation state. */
  status: SessionMessageStatus
  /** Bounded diagnostic for this invocation. */
  error?: string
  /** The provider adapter explicitly requires authentication for this failed turn. Generic provider codes and diagnostic text do not establish this fact. */
  authenticationRequired?: boolean
  /** This failed turn also failed independent required work, beside an authentication refusal or a usage limit. The person-facing diagnostic stays in error. Absent for a pure refusal or a pure usage limit. */
  requiredWorkFailed?: boolean
  /** A provider usage limit on this failed turn. Absent when the turn did not end in one. autoResuming is present only after a continuation has been scheduled. */
  usageLimit?: SessionUsageLimit
  /** A cost-limit refusal on this failed turn. Absent otherwise. Sibling of usageLimit. */
  budgetExhausted?: SessionBudgetExhausted
  /** The turn record's facts. Present on the messages of a turn in a group-owned session. */
  turnFacts?: SessionTurnFacts
  /** Execution that consumed this injected steering input; its shared reply answers this input. */
  steeringTarget?: string
  /** Provider observations in execution order; offsets address the retained SDK event sequence. */
  parts: SessionPart[]
  /** Target event count when steering was admitted locally; does not imply provider consumption timing. */
  steeringOffset?: number
  /** Where the first listed part starts in the whole turn, when the view begins partway through it. The person's message and the parts before it are read with sessions.getEarlier. Absent when the turn is listed from its start. */
  startsAt?: SessionPartPosition
  /** This turn's last accepted plan: the plan as its agent left it, whatever came after, with running saying whether this turn still runs. Listed with the turn's end, so a turn whose start is on an earlier page carries it on the piece listed here, never on the earlier piece. Absent when the turn never set one or its last call cleared it. */
  plan?: SessionAgentPlan
  /** The views this turn's agent showed, in the order it showed them, each as it is now whatever turn changed it since. Listed with the turn's end, as plan is. */
  views?: SessionAgentView[]
  /** Unix milliseconds when the turn was submitted. */
  submittedAtMs?: number
  /** Unix milliseconds when the turn entered active execution. */
  startedAtMs?: number
  /** Unix milliseconds when the turn settled. */
  endedAtMs?: number
  /** Count of distinct tool calls denied by a person during this turn. */
  permissionDenials?: number
  /** Milliseconds spent waiting on a person to answer permission reviews during this turn. */
  humanPermissionWaitMs?: number
  /** Token counts, context window occupancy, and reported cost for this turn. */
  usage?: SessionPromptUsage
}
/** A waiting input that may be removed before dispatch. */
export interface SessionPending {
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Waiting user input; empty for a message of images alone. */
  text: string
  /** Images waiting with this input, in attachment order. */
  attachments: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Files the waiting input points at, in attachment order. */
  files: LinkedFile[]
  /** The app that wrote this waiting input on the person's behalf; absent when the person wrote it. */
  mcpApp?: SessionMessageMcpApp
  /** The verified source turn whose agent wrote this waiting input. */
  agent?: SessionAgentSource
  /** The installed plugin that wrote this input, by its app id. Absent when none did. */
  plugin?: string
  /** Queue or steering admission. */
  mode: SessionPendingMode
}
/** The source session and turn whose agent wrote a message or note. Origin does not grant owner authority. */
export interface SessionAgentSource {
  /** Canonical ID of the session in which the sending agent ran. */
  sessionId: string
  /** ID of the source turn or the child turn a report concerns. */
  turnId: string
}
/** The MCP App that wrote a turn on the person's behalf (mcpApps.sendMessage): the tool call whose UI it is, and the MCP server and tool that call was to. */
export interface SessionMessageMcpApp {
  /** The execution the app's tool call belongs to. */
  turnId: string
  /** The app's tool call. */
  toolId: string
  /** The app's MCP server. */
  server: string
  /** The tool whose UI the app is. */
  tool: string
}
/** An exact option offered by the provider. */
export interface SessionPermissionOption {
  /** Opaque offered option identifier. */
  id: string
  /** Provider label for this option. */
  label: string
  /** What choosing this option decides for the reviewed request, as the gateway's domain classified the provider's offer: allow it, or deny it. A surface picks an option by this, never by its label or identifier. */
  effect: SessionPermissionOptionEffect
  /** Whether choosing it is remembered past the reviewed request: Nessa's rule for the project, trust in the app that asks, or the agent's own "don't ask again". A surface offers it as an always choice by this, never by its identifier. */
  remembers: boolean
}
/** Whether a permission option allows or denies the reviewed request. Only options that decide that one request are offered: the gateway offers no review with a choice that reaches further. */
export const SessionPermissionOptionEffect = { Allow: "allow", Deny: "deny" } as const
export type SessionPermissionOptionEffect =
  (typeof SessionPermissionOptionEffect)[keyof typeof SessionPermissionOptionEffect]
/** What happens if nobody answers this review, and when. Absent on a review that waits for a person. */
export interface SessionPermissionDeadline {
  /** How many milliseconds the review waits before this outcome is taken, measured when the review was armed. */
  waitMs: number
  /** Unix milliseconds on the gateway's clock when the deadline decides. A reloaded client counts down from this rather than starting waitMs again, measured from the view's serverNowMs rather than its own clock. */
  dueAtMs: number
  /** The outcome taken when the wait ends with no answer. */
  effect: SessionPermissionOptionEffect
  /** Past-tense reason recorded if the deadline wins: not blank, and free of control characters. A pending review does not show this sentence; it builds a line from the outcome and the wait. */
  reason: string
  /** True when the only refusal this agent offered stops the turn; never true for an allow. The pending line and the notice say that, rather than that the turn continues without the tool. */
  stopsTurn: boolean
}
/** What an agent asks to publish, as the gateway checked it. Allowing it publishes exactly this and nothing else. */
export interface SessionPublishAsk {
  /** The artifact. */
  artifactId: ArtifactId
  /** The version it publishes. */
  version: ArtifactVersion
  /** The artifact's name. */
  title: string
  /** What the page is. */
  kind: PageKind
  /** Who can open it. For an update, what the page already is. */
  access: PageAccess
  /** The first part of its address. Present for a first public publish. */
  name?: string
  /** Whether people use it together, live. */
  together: boolean
  /** The page it updates. Absent for a first publish. */
  pageId?: CloudPageId
  /** Where it opens. For a first public publish, where it is expected to: the answer names the real one. Absent for a first private publish. */
  url?: string
  /** Whether the page is taken down now, so that allowing it puts the page online again. */
  takenDown: boolean
  /** What the agent says changed. It is kept with the release and shown in the page's releases here. */
  note?: string
}
/** A pending review with all it shows, as reviews.read reads it for one entry of a view. */
export interface SessionPermission {
  /** The key the view lists it under. An answer names it, so a review whose identities are reused is never answered by mistake. */
  reviewId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Permission identity within the execution. */
  permissionId: string
  /** Tool being reviewed. */
  toolId: string
  /** Provider tool title. */
  title: string
  /** Complete offered choices; never silently shortened. */
  options: SessionPermissionOption[]
  /** Exact reviewed tool name. */
  toolName: string
  /** Who asked for this review: the agent or an MCP App. */
  origin: SessionPermissionOrigin
  /** What the review asks the person to allow. */
  ask: SessionPermissionAsk
  /** The reviewed input, exactly as the agent or the app gave it. */
  argumentsJson: string
  /** Present when the review answers itself if nobody does. Absent for a review that waits for a person, including an app review. */
  deadline?: SessionPermissionDeadline
  /** Present for a review of one of Nessa's browser tools: what it would read, open or do, as the gateway checks it. A surface words the card from this, never from argumentsJson. */
  browser?: SessionBrowserAsk
  /** Present for an agent's request to publish a page: exactly what allowing it publishes. A surface words the card from this, never from argumentsJson. */
  publish?: SessionPublishAsk
  /** Present when the review is of one plain git push the gateway could read: the commits it would send, as the session's folder is now. Absent says nothing about what the command does; argumentsJson stays what is allowed. */
  push?: SessionPush
}
/** What a waiting git push would send, read from the repository without asking the remote. It is read in the folder the command names, or in the session's. Left out when it can't be told for certain. */
export interface SessionPush {
  /** The remote's name, such as origin. */
  remote: string
  /** The branch on the remote. */
  branch: string
  /** The commits that branch does not have yet, newest first. For a branch the remote is not known to have, those no branch of the remote has. */
  commits: SessionPushedCommit[]
  /** How many further commits are left out. */
  more: number
  /** Whether the command may replace commits the branch already has on the remote. */
  forced: boolean
}
/** One commit a push would send. */
export interface SessionPushedCommit {
  /** The commit's full id. */
  id: string
  /** The first line of its message, cut to 200 characters. */
  title: string
}
/** One review waiting on a person, as a view lists it: its key, who asked, and the start of the tool's name. A view never leaves one out for its size. Read what it shows with reviews.read, and offer no answer until that has loaded. */
export interface SessionReviewEntry {
  /** The review's own key: new for every review opened, so a review whose identities are reused is a new entry. */
  reviewId: string
  /** Who asked: the agent, or an MCP App. */
  origin: "harness" | "mcpApp"
  /** The start of the reviewed tool's name, to say what the review is while the rest is read. */
  toolName: string
}
/** Bounded presentation of an observed tool call. */
export interface SessionTool {
  /** Gateway-owned background task bound to this original native call. Its running status remains authoritative after the provider turn ends. */
  backgroundTaskId?: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Tool call identity within the execution. */
  toolId: string
  /** Provider tool title. */
  title: string
  /** What the call does, as the provider categorised it. Empty until the provider has said, which is why a panel counts kinds it knows rather than assuming the rest are reads. */
  kind:
    | ""
    | "read"
    | "edit"
    | "search"
    | "fetch"
    | "execute"
    | "think"
    | "delete"
    | "move"
    | "switch_mode"
    | "other"
  /** Current provider tool status. */
  status: string
  /** Bounded provider-observed tool output and file changes; omitted content is marked. */
  details: string
  /** The call's input, one JSON object encoded: the arguments the agent reported with the call, or those its permission request asked with, whichever came last and fit. Empty when none was reported or none fit — never cut. */
  input: string
  /** The MCP server and tool the call went to, as the agent's harness named them (Claude's harness replaces characters outside [A-Za-z0-9_-] in a tool name with _); absent for a harness's own tools and where the harness does not say which server. */
  mcp?: SessionMcpTool
  /** The call's structured result (MCP structuredContent) as JSON text, when the harness passed it on and it fits; absent otherwise. The result's text stays in details either way. */
  structuredContent?: string
  /** The hooks choice of the process start this tool call ran under, saved with the call so it survives a gateway restart. Absent when that start recorded none: a harness without the choice, or a call saved before it was recorded. Recorded input and output are what the model proposed or the tool returned, and a hook may have changed or approved them when this is on. */
  nativeHooks?: NativeHooksChoice
  /** When the gateway first heard of the call, in Unix milliseconds, saved with the call so it survives a restart. Absent for a call saved before the time was recorded. */
  startedAtMs?: number
  /** When the gateway heard the call completed or failed, in Unix milliseconds. Absent while the call runs, for a call that never settled, and for a call saved before the time was recorded. */
  endedAtMs?: number
  /** The files the call changed, as the agent reported them and in its order, at most 16. The same changes are written into details as text; these are for a reader that draws them, and the first a view gives up for room, before any turn. Absent when the call reported none. */
  changes?: SessionToolChange[]
  /** The call changed files changes does not list: more than 16, one whose path is past its bound, or the list was given up for room. A reader totalling changes knows the total is not the call's. Absent when changes lists every file the call reported. */
  changesCut?: boolean
  /** Subagent tool calls attributed to this parent tool step, in the order they were observed, at most 32. Absent when none were observed. */
  steps?: SessionToolStep[]
  /** This parent tool step had more subagent tool calls than steps lists, or the list was given up for room. Absent when steps lists every subagent tool call observed. */
  stepsCut?: boolean
}
/** One subagent tool call attributed to a parent tool step. */
export interface SessionToolStep {
  /** Subagent tool call identity. */
  toolId: string
  /** Provider tool title. */
  title: string
  /** What the subagent call does, as the provider categorised it. */
  kind:
    | ""
    | "read"
    | "edit"
    | "search"
    | "fetch"
    | "execute"
    | "think"
    | "delete"
    | "move"
    | "switch_mode"
    | "other"
  /** Current subagent tool status. */
  status: string
  /** When the gateway first heard of the subagent call, in Unix milliseconds. */
  startedAtMs?: number
  /** When the gateway heard the subagent call completed or failed, in Unix milliseconds. */
  endedAtMs?: number
}
/** One file a tool call changed: its path, and its text before and after. */
export interface SessionToolChange {
  /** The file's path as the agent named it, unresolved. A change to a file whose path is longer than 4096 bytes is not listed, and changesCut says so. */
  path: string
  /** The text before the change, cut past 7000 bytes. Absent when the agent did not say — a file it created reads that way — which differs from an empty file. */
  before?: string
  /** The text after the change, which may be empty, cut past 7000 bytes. */
  after: string
  /** A side was longer than 7000 bytes and is cut, so the two sides do not say the whole change. */
  cut: boolean
}
/** An MCP tool's identity: the server by the name it was configured under, and the tool on it; the UI the tool declared, when known; and the arguments the gateway's connection saw for the call, when it could match them. */
export interface SessionMcpTool {
  /** The MCP server's configured name. Which names are valid is the SDK domain's rule (McpTool); only its byte bound is repeated here, generated for both sides. */
  server: string
  /** The tool's name on that server, under the same rule. */
  tool: string
  /** The ui:// resource of the tool's MCP App, as the gateway's own connection to the server last listed the tool (no harness passes it through ACP); absent when the tool declared none or it is not known. Which URIs are valid is the SDK domain's rule (UiResourceUri); only its byte bound is repeated here. */
  resourceUri?: string
  /** The call's arguments, one JSON object encoded, as the gateway's MCP connection saw them. The same bound as a review and an app's own call (maxMcpArgumentsBytes). Absent when the call did not go through that connection, the harness named no call id it could match, or the arguments did not fit — never cut. */
  argumentsJson?: string
}
/** Which of a view's lent tools an agent may use: all, only those whose call needs a right that reads, or none. */
export const CompanionLends = {
  Everything: "everything",
  Reading: "reading",
  Nothing: "nothing",
} as const
export type CompanionLends = (typeof CompanionLends)[keyof typeof CompanionLends]
/** One view that stands beside a session now. The window shows a button for it and opens it large, with the session at its side. */
export interface SessionCompanion {
  /** The plugin whose view it is. Absent for a view of Nessa's own. */
  pluginId?: string
  /** Which of its views. */
  view: string
  /** What the page shows, in the plugin's own words. The page is told it in nessa/app-context. */
  at?: string
  /** What it is called, such as a phone's name. */
  title: string
  /** How it is doing now, in a few words. Absent when there is nothing to say. */
  status?: string
  /** How much of what the view lends the session's agent may use. */
  lends: CompanionLends
  /** Which of the view's tools the session's agent used last. Absent until it uses one, and again once the view shows something else. */
  lastUse?: SessionCompanionUse
}
/** One use of a tool that a view lends, made by the session's agent. */
export interface SessionCompanionUse {
  /** New for each use, and higher than the ones before. */
  number: number
  /** The tool, by the name its view gives it. */
  tool: string
  /** The whole numbers the agent sent. What it sent as text is left out. */
  sent: SessionCompanionUseNumber[]
  /** The whole numbers the tool answered, such as where it touched, as many as fit with those sent in 16. Absent until it has answered, and when there are none. */
  answered?: SessionCompanionUseNumber[]
}
/** One whole number an agent sent with a tool, or the tool answered. */
export interface SessionCompanionUseNumber {
  /** What the tool calls it. */
  name: string
  /** The number. */
  value: number
}
/** One opening of a session's cloud machine: each step it took, while it runs and once it ended. */
export interface SessionSetup {
  /** running: a step is under way. ready: the agent started. failed: the machine or the agent did not start; the send or turn that waited says why. */
  state: "running" | "ready" | "failed"
  /** The message whose send this opening served, when a send started it. Absent for an opening nothing sent. */
  turnId?: string
  /** The steps in the order they began. Only the last can still be under way. */
  steps: SessionSetupStep[]
}
/** One step of getting a cloud machine ready. */
export interface SessionSetupStep {
  /** creating: a new machine is being made. waking: a resting machine is being started. installing: this build of Nessa is being put on it. connecting: the gateway is reaching it. starting: the agent is being started there. */
  step: "creating" | "waking" | "installing" | "connecting" | "starting"
  /** Unix milliseconds on the gateway's clock when the step began; measure against the view's serverNowMs. */
  startedAtMs: number
  /** Unix milliseconds on the gateway's clock when the step ended. Absent while it runs. */
  endedAtMs?: number
}
/** Bounded full replacement of the current live session view. Polling never implies cancellation or durable streaming storage. */
export interface SessionView {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Opaque revision; compare for equality, never numeric ordering. */
  revision: string
  /** The gateway's Unix milliseconds when it made this view. A client measures each deadline's dueAtMs against this, not against its own clock, so a clock on another machine that is ahead or behind does not move the countdown. */
  serverNowMs: number
  /** Recent turns with current streamed output. */
  messages: SessionMessage[]
  /** Current removable queue entries. */
  pending: SessionPending[]
  /** Every review waiting on a person now, oldest first: the agent's (the SDK holds at most MAX_OPEN_REVIEWS open) and then the MCP Apps'. Each entry is small and of fixed size, and a bounded view gives up everything else before any of them, so none is ever left out. */
  permissions: SessionReviewEntry[]
  /** Recent tool states. */
  tools: SessionTool[]
  /** The plan the person is following now: the agent's newest accepted update_plan call on the nessa-agents server, while no later turn the person started has begun and it is not finished with nothing from its turn on running. Those calls stay listed in tools (every tool part has its row); a reader draws them as plans, not as steps. Sent whole, never given up for the view's size. Absent when the newest accepted call cleared the plan, when a later turn the person started has begun, when it is finished and nothing from its turn on runs, or before any. */
  plan?: SessionAgentPlan
  /** Agent operation support. */
  capabilities: SessionCapabilities
  /** Current provider attachment lifecycle. */
  lifecycle: SessionLifecycle
  /** Something no read gives back was omitted to bound this response: a gap between the turns listed, notes, artifacts, or whole interactions; interactionViewError explains omitted actionable units. Older turns that only come before the first one listed are earlier instead. */
  truncated: boolean
  /** Turns, or the start of the first turn listed, came before what this view lists. They are read with sessions.getEarlier, before the first message's start. */
  earlier: boolean
  /** Why complete pending reviews or questions cannot safely be shown; do not infer omitted choices or question fields. */
  interactionViewError?: string
  /** All currently pending execution IDs are represented, so an exact reorder may be attempted. */
  queueComplete: boolean
  /** Committed physical transcript completeness and freshness, independent of display truncation. */
  transcriptState:
    "not_loaded" | "partial" | "complete_empty" | "complete" | "stale" | "unknown"
  /** Configured provider, model and working directory for this session. */
  runtime?: SessionRuntime
  /** Getting a cloud machine ready for this session's agent, as this gateway saw it since it started, oldest first: the opening under way, if any, and the last one that finished. Held in memory only, so absent after a restart and for a session that runs on no cloud machine. */
  setup?: SessionSetup[]
  /** What stands beside this session now, the one put there first first, and its services last. Views that were put there are held in memory only, so they are gone after a restart. Absent while there is none. */
  companions?: SessionCompanion[]
  /** Views on turns before the first one listed that changed or were pressed since they were shown, the latest first, each as it is now. A reader that holds those turns replaces the view it holds. Only the latest are here; sessions.getEarlier gives every turn with its views as they are now, and a press on an older version answers view_changed. */
  changedViews?: SessionAgentView[]
  /** How timers stand whose views are on turns before the first one listed, the last changed first. A reader that holds those turns gives each view its clock. */
  timerClocks?: SessionTimerClock[]
  /** The session's latest lease: where its agent runs and under what limits, or why it could not. Absent before any lease was recorded. */
  lease?: SessionLease
  /** The newest version of each artifact the session records, whether its agent published it under a lease the session held or a person wrote it, the newest 64 in the order they were recorded; empty before any was. A record is history and stays when the hold is let go, as closing the session does; whether the bytes are still held is asked when they are fetched. An older one is left out of the list, not out of the session, and the list may give up its oldest entries to bound the response. */
  artifacts: SessionArtifact[]
  /** How many artifacts the session shows in all, of which artifacts lists the newest. */
  artifactsTotal: number
  /** True when the gateway could not read the session's artifacts for this answer: artifacts is empty and artifactsTotal 0, and nothing is known about which it has. Absent otherwise. */
  artifactsUnread?: boolean
  /** Notes left in the session (sessions.addNote), the newest 64 in the order they were left; empty before any was. An older one is left out of the list, not out of the session, and the list may give up its oldest entries to bound the response. */
  notes: SessionNote[]
  /** Switches to another agent or model, and the fork the session began as, in the order they were recorded; empty before any. */
  handoffs: SessionHandoff[]
  /** Records this read could not apply, oldest first, at most 32. Empty when every record could be read. A chat with no turns may still list these. Each is one line in the transcript. The line is where a future report action attaches; this view carries no report control. */
  unreadable: SessionUnreadable[]
  /** True when more records could not be read than the 32 lines in unreadable. Those records were still skipped. The transcript ends with one line: More parts of this session couldn't be read. */
  unreadableTruncated: boolean
  /** Name the gateway derived from the session's first message, or the one a person renamed it to, the same one sessions.list shows; null before anything was said. */
  title: string | null
  /** Every question the agent is waiting on now, oldest first (the SDK holds at most MAX_OPEN_QUESTIONS open). Each entry is small and of fixed size, and a bounded view gives up everything else before any of them, so none is ever left out. */
  questions: SessionQuestionEntry[]
  /** Last durably committed preset. */
  approvalMode: ApprovalMode
  /** Presets supported by this model. */
  approvalModes: ApprovalModeChoice[]
  /** Present while a change is in progress or recovery is required. */
  approvalModeChange?: ApprovalModeChange
  /** Pending correlated model change; the confirmed selection remains authoritative. */
  modelChange?: ModelChange
  /** Whether this gateway schedules one continuation when a usage limit resets. The preference is the gateway's, shared by every session, and defaults to false. The card copies Auto-resuming only when a schedule for that turn has been accepted. */
  usageLimitAutoContinue?: boolean
  /** Native effect boundary of the last confirmed model change. */
  modelChangeEffect?: ModelChangeEffect
  /** The session's agent, present whether or not one is open and whether or not `model` is still offered. */
  agent: string
  /** The session's selected catalog model, present whether or not an agent is open. */
  model: string
  /** The session this one is a side chat of (sessions.fork with `side`). Its agent was given that session's newest turns, as many as a copy holds, and `handoffs` does not list them. Absent for any other session. */
  sideOf?: string
  /** The caller's own open side chat of this session (sessions.fork with `side`), which no list names. Read, send to and delete it as any session. Absent while there is none. */
  sideSession?: string
  /** The question this side chat's agent asked its owner with ask_owner or request_access, waiting for an answer, as `ask` on a list row tells it for any other session. Absent when nothing is asked, and for a session that is no side chat. */
  sideAsk?: OwnerAsk
  /** The session shows only what its agent posts (`post_message`): each turn's `parts` hold its posts, and its last reply when it is not another agent's work, or the person wrote into it, and no post came after what they wrote. `tools` lists only the calls of a turn that ended without a word. sessions.getTranscript reads all of it. Absent for a session that shows everything. */
  postsOnly?: true
  /** The org sandbox this session runs in, carried by its view. Absent for a session that does not run in an org sandbox. */
  sandbox?: SessionSandbox
  /** Session-wide folded token totals and latest live context window occupancy. */
  usage?: SessionPromptUsage
  /** Total distinct tool calls denied by a person across this session. */
  permissionDenials?: number
}
/** Idempotently create or reopen one named session. */
export interface SessionsCreateParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Coding agent this session runs on for its whole life. Omitted takes the gateway's configured default. Ignored when the session already exists, which is reopened on the agent it was created with. */
  agent?: string
  /** Initial catalog model identifier; ignored on reopen. Use sessions.setModel to change an existing chat. */
  model?: string
  /** Initial preset, default ask; ignored on reopen. */
  approvalMode?: ApprovalMode
  /** Where this session's agent runs: here, the only place there is, since every gateway runs only its own agents (ADR 1417). Any other name is refused environment_not_configured; omitted runs it here. */
  environment?: string
  /** The project the session is in for its whole life, one projects.list returns: its agent works in that project's folder and is told the project's notes and resources. Omitted, or default, puts the session in no project: it works in the gateway's configured workspace. A project other than default runs on the gateway's own machine, so it is refused invalid_request beside an environment. project_not_found when the caller has no such project. Ignored when the session already exists, which stays in the project it was created in. */
  projectId?: string
  /** Where the session works, from a branch or as the gateway decides. Omitted leaves the project's folder as it is. Refused invalid_request for a fork. Ignored when the session already exists. */
  base?: SessionBase
  /** The caller's own saved agent and skills the session runs on for its whole life. Ignored when the session already exists. */
  startsWith?: SessionStart
}
/** A saved agent, saved skills, or both, from definitions.list. The gateway settles each on one exact version when it creates the session, and the session keeps those whatever is saved or used later. The agent's coding agent, model and effort are taken where the request names none. A skill named here replaces the agent's own skill of that name. Works on Claude and Codex, where the session then loads no skills but these. A person's own requests only: not_allowed for an app, a grant or a share. definition_not_found when one is not saved, has no such version or is put away. definition_not_usable when the coding agent can't be told a saved agent, or the instructions and the list of skills are together over 98304 bytes. */
export interface SessionStart {
  /** The saved agent. */
  agent?: SavedVersion
  /** Saved skills, each name once. With the agent's own at most 32. */
  skills?: SavedVersion[]
}
/** One saved agent or skill. */
export interface SavedVersion {
  /** Its name among the caller's own. */
  name: string
  /** Exactly this version. Omitted takes the one in use now. */
  version?: number
}
/** Where a new session works. With ownCopy and no branch the gateway decides: the agent works in a copy of its own from the branch the project's folder is on when that folder is a Git repository with nothing uncommitted, no submodules and at most 50,000 files and 1 GiB, and otherwise, or when the copy can't be made within 30 seconds, in the project's folder. A project's coordinator, and a session in no project, always work in the folder. own_copy_not_made then means only that a copy a try left behind can't be cleared yet. With a branch the session starts from it. With ownCopy the agent works in a copy of the repository made for this session, on a new branch that begins where the named one is now; the copy goes when the session is deleted, unless it holds work no commit has. Files Git ignores are not counted as work and go with it. Without it the agent works in the project's folder, which must be on the branch already. */
export interface SessionBase {
  /** A local branch of the project's repository, such as main. Omitted lets the gateway decide, and is refused invalid_request without ownCopy. */
  branch?: string
  /** Whether the session gets its own copy of the repository. */
  ownCopy: boolean
  /** What the session is for, such as the start of its first message. The new branch is named after its first plain words. It names nothing else, so a retry is not told apart by it. */
  about?: string
}
/** Session ready for read and admission. */
export interface SessionCreateResult {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Inspect the selected Nessa session without opening an agent. */
export interface SessionsGetIdentityParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Committed session settings and visible direct delegation relationships. The selected model is not provider attestation. */
export interface SessionIdentity {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Display title of the session, if one has been set. */
  title?: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  rootSessionId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  parentSessionId?: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  delegatedBy?: string
  /** Committed agent harness name assigned to the session, if selected. */
  agent?: string
  /** Committed model identifier selected for the session. */
  model: string
  /** Committed tool approval mode configured for the session. */
  approvalMode: string
  /** Identifier of the currently active turn execution, if one is running. */
  activeTurnId?: string
  /** Direct child subagent sessions visible to the caller. */
  subagents: SessionChild[]
  /** Whether additional child subagent records exist beyond this page. */
  truncated: boolean
  /** Whether delegation ownership and child lifetime records were available. */
  ownershipKnown: boolean
  /** Short guidance naming the transcript and delegation tools available for this session. */
  guidance: string
}
/** A direct child visible to this reader. */
export interface SessionChild {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Display title of the child session, if one has been set. */
  title?: string
  /** Committed agent harness name assigned to the child session, if selected. */
  agent?: string
  /** Committed model identifier selected for the child session. */
  model: string
  /** Whether the child session lifetime is currently open. */
  open: boolean
}
/** Page earlier session turns without opening an agent. */
export interface SessionsGetTranscriptParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Exclusive turn index returned as next. */
  before?: number
  /** Maximum number of turns to return in this page. */
  limit?: number
  /** Whether to include reported tool inputs and results on each returned turn. */
  includeTools?: boolean
}
/** Literal case-insensitive search in messages and reported tool activity. */
export interface SessionsSearchTranscriptParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Exclusive turn index returned as next. */
  before?: number
  /** Maximum number of matching turns to return in this page. */
  limit?: number
  /** Non-empty literal search query matched case-insensitively against messages and tool activity. */
  query: string
}
/** Read a range of an upload referenced by this session. */
export interface AttachmentsReadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** SHA-256 digest identifier of the upload returned by read_transcript. */
  attachmentId: string
  /** Zero-based byte offset within the stored upload from which to read. */
  offset?: number
}
/** A stored upload referenced by a message. */
export interface TranscriptAttachment {
  /** SHA-256 digest identifier of the stored upload. */
  attachmentId: string
  /** MIME media type of the stored upload. */
  mediaType: string
  /** Total size of the stored upload in bytes. */
  size: number
  /** Original filename of the upload, if supplied. */
  name?: string
}
/** Public tool activity as reported by the agent. */
export interface TranscriptTool {
  /** Identifier of the reported tool call within the turn. */
  toolId: string
  /** Human-readable title describing the tool invocation. */
  title: string
  /** Reported execution status of the tool call. */
  status: string
  /** Formatted input summary reported for the tool call. */
  input: string
  /** Formatted output or detail text reported for the tool call. */
  details: string
}
/** A saved turn or copied fork text. Clipped indicates that details were shortened for this page. */
export interface TranscriptTurn {
  /** Zero-based ordinal index of this turn in the session transcript. */
  turn: number
  /** Execution identifier of the saved turn, omitted for copied fork text. */
  turnId?: string
  /** User prompt text recorded for this turn. */
  said: string
  /** Assistant text reply recorded for this turn. */
  reply: string
  /** Reported tool activity for this saved turn when includeTools was requested or during transcript search. */
  tools?: TranscriptTool[]
  /** Uploads referenced by the user message in this turn, if any. */
  attachments?: TranscriptAttachment[]
  /** What the person wrote in the sending agent's chat, attached to this turn's message by that agent. Absent when it attached nothing. */
  personWords?: SessionPersonWords[]
  /** Whether message text, attachments, or tool activity were shortened to fit the page budget. */
  clipped: boolean
}
/** Newest first. Parent names the immediate fork source. Omitted turns count older turns excluded when copying a fork. */
export interface TranscriptPage {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  rootSessionId: string
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  parentSessionId?: string
  /** Number of older turns excluded when this session copied a fork history. */
  omittedTurns: number
  /** Transcript turns returned in newest-first order. */
  items: TranscriptTurn[]
  /** Exclusive turn index to pass as before to fetch older turns, omitted when no older turns remain. */
  next?: number
}
/** Base64 bytes at offset. Continue at nextOffset until absent. */
export interface TranscriptAttachmentRange {
  /** SHA-256 digest identifier of the stored upload. */
  attachmentId: string
  /** MIME media type of the stored upload. */
  mediaType: string
  /** Total size of the stored upload in bytes. */
  size: number
  /** Byte offset at which this chunk starts. */
  offset: number
  /** Base64-encoded bytes read from the stored upload starting at offset. */
  data: string
  /** Next byte offset to request if unread bytes remain, omitted at end of upload. */
  nextOffset?: number
}
/** Capture the locally active execution without opening a provider. Null means no active execution; bounded transcript views are not used to select it. */
export interface SessionsGetActiveTurnResult {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  turnId: string | null
}
/** A place in a turn: the part, counted from the turn's first, and the byte within that part's text. */
export interface SessionPartPosition {
  /** The part, counted from the turn's first part. */
  part: number
  /** The UTF-8 byte within that part's text where the place falls; 0 at the part's start. */
  byte: number
}
/** A place in a session's history: the start of a turn, before the person's message, when at is absent; otherwise a place among the turn's parts, after the person's message. */
export interface SessionPoint {
  /** The turn the point is in. */
  turnId: string
  /** A place among the turn's parts, after the person's message; absent for the turn's start, before it. */
  at?: SessionPartPosition
}
/** Read what came before a point in the session's history: the turns nearest it that fit one frame. Its end is a point (before) or the start of a turn named by its place (beforeTurn), exactly one of the two. With after or fromTurn, at most one of them, only what comes after that point or from that turn's start, to fill a gap. */
export interface SessionsGetEarlierParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Where what is read ends: the first point the reader already holds. */
  before?: SessionPoint
  /** Where what is read ends: the start of the turn at this place in the history, its turn. */
  beforeTurn?: number
  /** Where what is read starts, when the reader holds what comes before it; absent to read back toward the first turn. */
  after?: SessionPoint
  /** Where what is read starts: the start of the turn at this place in the history. */
  fromTurn?: number
}
/** What came before a point, oldest first, ending where the point is. The first message starts partway through its turn when it carries startsAt. */
export interface SessionEarlier {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The turns before the point, oldest first; the first may start partway (startsAt) and the last may end partway, where the point falls. */
  messages: SessionMessage[]
  /** The calls the messages made. */
  tools: SessionTool[]
  /** The fork the session began as, with its copied turns, on the page that reaches the start; empty otherwise. */
  handoffs: SessionHandoff[]
  /** Something comes before the first message's start (after the after point, when one was given). */
  more: boolean
  /** The page left out something no read gives back, as a view's truncated says. */
  truncated: boolean
}
/** Read the current bounded projection. */
export interface SessionsGetParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Which of the caller's sessions to list: those not archived, unless archived ones are asked for. */
export interface SessionsListParams {
  /** List only archived sessions when true; only unarchived ones when false or absent. */
  archived?: boolean
}
/** One question an agent asked its session's owner with ask_owner, and what became of it: still waiting (no outcome), answered by the owner's next message, or replaced by a newer ask before anyone answered. */
export interface OwnerDecision {
  /** What the agent asked, as it asked it. */
  ask: OwnerAsk
  /** How it stopped waiting; absent while it waits. */
  outcome?: OwnerDecisionOutcome
  /** While it waits: the owner paused its auto-pick (decisions.setAutoPick). Absent otherwise. */
  autoPickPaused?: true
  /** While it waits: when auto-pick sends the recommended choice for the owner, in Unix milliseconds. Absent when it will not: the agent did not allow it, the owner turned auto-pick off, or paused it. */
  autoPickDueAtMs?: number
  /** Whether decisions.showAnyway can still reopen this ask: the decision helper sent it back and nobody has reopened it. Absent otherwise. */
  canShowAnyway?: true
}
/** How an ask stopped waiting: decided, returned to the agent by the person (Rethink) because the question rests on something that is not so, replaced by a newer ask before anyone answered, or withdrawn because the person it was for could no longer use the session. */
export const OwnerDecisionState = {
  Decided: "decided",
  Returned: "returned",
  Replaced: "replaced",
  Withdrawn: "withdrawn",
} as const
export type OwnerDecisionState =
  (typeof OwnerDecisionState)[keyof typeof OwnerDecisionState]
/** How an ask stopped waiting. A decided one carries the answer as text, choice when it names one, and settledBy; a returned one carries the person's words as reason and settledBy; a replaced one carries by; a withdrawn one carries none of them. */
export interface OwnerDecisionOutcome {
  /** Decided, returned, replaced or withdrawn. */
  state: OwnerDecisionState
  /** The answer as sent, trimmed and cut on a character boundary to 1024 bytes. The whole message is in the session. */
  text?: string
  /** Returned: the person's message sending it back, trimmed and cut on a character boundary to 1024 bytes. */
  reason?: string
  /** Decided: index into the ask's choices of the one the message names, its label or its label then ". " and a note. Absent when the message is the owner's own words. */
  choice?: number
  /** Replaced: the askId of the ask that took its place. */
  by?: string
  /** Decided or returned: who settled it through decision.settle; pill and helper may return. chat is a message typed in the chat; pill and voice an answer naming its ask from the decision page or a voice call; auto_pick the recommended choice sent once the wait was over; helper the decision helper. */
  settledBy?: "session" | "pill" | "voice" | "auto_pick" | "helper"
  /** When it stopped waiting, in Unix milliseconds. */
  atMs: number
}
/** Attach or replace a short reason on a settled decision within 10 minutes of confirmation. */
export interface DecisionsExplainParams {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Why the person decided as they did. */
  reason: string
  /** Optional session UUID where the ask originated. */
  sessionId?: string
}
/** Recorded explanation on a settled decision. */
export interface DecisionsExplainResult {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Recorded reason for the decision. */
  reason: string
  /** Unix epoch milliseconds when the reason was recorded. */
  explainedAtMs: number
}
/** A follow-up change note attached to a confirmed decision. */
export interface DecisionChangeNote {
  /** The follow-up message, cut to 240 bytes. The whole message is in the session. */
  text: string
  /** Unix epoch milliseconds when the change note was recorded. */
  atMs: number
}
/** Page the caller's project decision log, newest first. */
export interface DecisionsListSettledParams {
  /** Optional project identifier to filter log rows. */
  projectId?: string
  /** Opaque cursor from the previous page of log rows. */
  after?: string
  /** Maximum number of log rows to return. */
  limit?: number
}
/** One row in the project decision log. */
export interface DecisionLogRow {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Project identifier that owns this decision. */
  projectId: string
  /** Session UUID where the ask originated, if still available. */
  sessionId?: string
  /** The owner ask presented for this decision. */
  ask: OwnerAsk
  /** Recorded settlement outcome, if settled. */
  outcome?: OwnerDecisionOutcome
  /** Whether the settled choice went against the agent's recommendation. */
  againstRecommendation: boolean
  /** Optional reason recorded by the person who settled the decision. */
  reason?: string
  /** Unix epoch milliseconds when the reason was recorded. */
  explainedAtMs?: number
  /** Why the decision helper answered this ask, when it did. */
  helperReason?: string
  /** The newest changes sent to the agent after the decision, oldest first. */
  changes: DecisionChangeNote[]
  /** Unix epoch milliseconds when the agent asked. */
  askedAtMs: number
  /** Unix epoch milliseconds when the ask was surfaced to the person. */
  shownAtMs?: number
  /** Unix epoch milliseconds when the decision was settled. */
  decidedAtMs?: number
}
/** One page of the caller's project decision log. */
export interface DecisionsListSettledResult {
  /** Decision log rows ordered newest first. */
  items: DecisionLogRow[]
  /** Opaque cursor to fetch the next older page, omitted at the end. */
  next?: string
}
/** Compute Overview statistics across all projects or one project directly from the project decision log. */
export interface DecisionsGetOverviewParams {
  /** Optional project identifier to scope overview statistics. */
  projectId?: string
}
/** Aggregate decision counts for an overview scope. */
export interface DecisionOverviewTotals {
  /** Total settled decisions. */
  decided: number
  /** Decisions settled by the person. */
  byYou: number
  /** Decisions settled by the helper or auto-pick. */
  byHelper: number
  /** Decisions settled against the agent's recommendation. */
  against: number
  /** Asks returned to the agent without settling. */
  sentBack: number
  /** Decisions where the helper's prediction matched the person's choice. */
  guessed: number
  /** Decisions with a recorded helper prediction. */
  predicted: number
  /** Confirmed project rules in scope. */
  rules: number
}
/** Daily settled decision counts in the overview window. */
export interface DecisionDayBucket {
  /** UTC midnight Unix epoch milliseconds for the day bucket. */
  dayMs: number
  /** Decisions settled by the person on this day. */
  byYou: number
  /** Decisions settled by the helper or auto-pick on this day. */
  byHelper: number
}
/** Per-project decision totals shown in the overview. */
export interface DecisionProjectSummary {
  /** Project identifier. */
  projectId: string
  /** Display name of the project. */
  name: string
  /** Aggregate decision counts for this project. */
  totals: DecisionOverviewTotals
  /** Whether the project has a vision document configured. */
  vision: boolean
}
/** Actor category for a recent overview decision row. */
export const DecisionRecentActor = {
  You: "you",
  Helper: "helper",
  SentBack: "sent-back",
} as const
export type DecisionRecentActor =
  (typeof DecisionRecentActor)[keyof typeof DecisionRecentActor]
/** Summary of one recent settled decision in the overview. */
export interface DecisionRecentRow {
  /** Ask identifier in the project decision log. */
  askId: string
  /** Question text of the ask. */
  question: string
  /** Chosen answer label or text. */
  answer: string
  /** Actor category that settled or returned the ask. */
  by: DecisionRecentActor
  /** Whether the settled choice went against the agent's recommendation. */
  against: boolean
  /** Short summary of what the decision taught, if a reason was given. */
  taught?: string
  /** Session holding this decision. */
  sessionId?: string
  /** Whether decisions.showAnyway can still reopen this ask: the decision helper sent it back and nobody has reopened it. */
  canShowAnyway: boolean
}
/** Overview statistics computed from the caller's project decision log. */
export interface DecisionsGetOverviewResult {
  /** Scoped project identifier, or omitted for all projects. */
  projectId?: string
  /** Daily decision counts across the overview window. */
  days: DecisionDayBucket[]
  /** Aggregate decision counts for the requested scope. */
  totals: DecisionOverviewTotals
  /** Per-project decision summaries. */
  projects: DecisionProjectSummary[]
  /** Most recent settled decisions in the requested scope. */
  recent: DecisionRecentRow[]
  /** Open project rule proposals waiting for a person's review. */
  proposals: ProjectRuleProposal[]
  /** Most common guess assumptions agents still make in the requested scope. */
  guesses: DecisionAgentGuess[]
  /** Currently open rule question for the requested scope, if one is waiting. */
  nextQuestion?: DecisionRuleQuestion
  /** Persisted helper settings for the requested scope. */
  helper: DecisionHelperSettingsState
  /** Notes the decision helper keeps about how the person decides in this scope. */
  notes: DecisionHelperNote[]
  /** Whether projects, recent rows, proposals, or guesses were capped to the protocol limit. */
  truncated: boolean
  /** Whether more helper notes exist in this scope than notes carries. */
  notesTruncated: boolean
}
/** Structured origin of a project rule or proposal; never carries a person's private decision reason. */
export interface ProjectRuleSource {
  /** Category of origin that produced the rule or proposal. */
  kind:
    | "vision_doc"
    | "decision_ask"
    | "confirmed_assumption"
    | "rule_question"
    | "helper_note"
    | "manual"
  /** Short human-readable source label shown next to the rule. */
  label: string
  /** Decision or rule-question ask identifier when originated from an ask. */
  askId?: string
  /** Zero-based assumption index when originated from a confirmed assumption. */
  assumption?: number
  /** Link to the vision document when originated from a vision document. */
  visionUrl?: string
  /** Content digest of the referenced vision document. */
  contentHash?: string
}
/** One committed revision entry in a project rule's append-only history. */
export interface ProjectRuleHistoryEntry {
  /** Revision number assigned by this change. */
  revision: number
  /** Transition recorded at this revision. */
  action: "confirm" | "edit" | "retire" | "decline"
  /** Principal identifier of the person who made this change. */
  actor: string
  /** Unix timestamp in milliseconds when the change committed. */
  atMs: number
  /** Rule statement recorded at this revision. */
  text: string
}
/** One project rule record with its state, current revision, origin, and optional history. */
export interface ProjectRuleRecord {
  /** Stable identifier of the rule within the project. */
  ruleId: string
  /** Project identifier owning this rule, or all for a person's own rule in every project. */
  projectId: string
  /** Short statement agents follow without asking. */
  text: string
  /** Lifecycle state of the rule. */
  state: "confirmed" | "retired" | "declined"
  /** Monotonic revision incremented on every committed change. */
  revision: number
  /** Structured origin of this rule. */
  source: ProjectRuleSource
  /** Unix timestamp in milliseconds of the latest revision. */
  updatedAtMs: number
  /** Append-only history of committed revisions when requested. */
  history?: ProjectRuleHistoryEntry[]
}
/** Proposed project rule waiting for a person to confirm or dismiss. */
export interface ProjectRuleProposal {
  /** Stable identifier of the proposal. */
  proposalId: string
  /** Project identifier the proposal belongs to. */
  projectId: string
  /** Proposed rule statement. */
  text: string
  /** Actor who proposed the rule. */
  proposer: string
  /** Structured origin of the proposal. */
  source: ProjectRuleSource
  /** Existing rule identifier when proposing an update to a rule. */
  ruleId?: string
  /** Rule revision this proposal was based on (0 for a new rule). */
  baseRevision: number
  /** True when the targeted rule moved past baseRevision or is no longer confirmed. */
  stale: boolean
  /** Unix timestamp in milliseconds when the proposal was created. */
  createdAtMs: number
}
/** Parameters for reading a project's rules and pending proposals. */
export interface ProjectsListRulesParams {
  /** Project identifier (project id, default, or all for the person's own rules in every project). */
  projectId: string
  /** Filter the response to one rule identifier and its matching proposals. */
  ruleId?: string
  /** Include per-rule revision history when true. */
  includeHistory?: boolean
  /** Include retired and declined rules in addition to confirmed rules when true. */
  includeInactive?: boolean
}
/** Rules and open proposals for one project. */
export interface ProjectsListRulesResult {
  /** Project identifier. */
  projectId: string
  /** Matching rules in force in the project at their current revisions: its own, then the person's own for all projects. */
  items: ProjectRuleRecord[]
  /** Open proposals waiting for review in this project. */
  proposals: ProjectRuleProposal[]
  /** Whether rules, proposals, or per-rule history entries were capped to the protocol payload limit. */
  truncated: boolean
}
/** Operation requested through projects.changeRule. */
export const RuleChangeAction = {
  Propose: "propose",
  Confirm: "confirm",
  Reject: "reject",
  Edit: "edit",
  Retire: "retire",
  Decline: "decline",
  AskQuestion: "ask_question",
} as const
export type RuleChangeAction = (typeof RuleChangeAction)[keyof typeof RuleChangeAction]
/** Parameters for changing a project rule, proposal, or opening a rule question. */
export interface ProjectsChangeRuleParams {
  /** Project identifier (project id, default, or all for the person's own rules in every project). */
  projectId: string
  /** Mutation to perform under Cedar action projects.changeRule. */
  action: RuleChangeAction
  /** Target rule identifier for edit, retire, decline, or updating proposals. */
  ruleId?: string
  /** Target proposal identifier when confirming or rejecting a proposal. */
  proposalId?: string
  /** Expected current rule revision for compare-and-set edits, retires, declines, and proposal confirmation. */
  ifRevision?: number
  /** Rule or proposal text. */
  text?: string
  /** Structured origin of the rule, proposal, or rule question. */
  source?: ProjectRuleSource
}
/** Outcome of a committed projects.changeRule request. */
export interface ProjectsChangeRuleResult {
  /** Project identifier. */
  projectId: string
  /** Updated rule record when the change committed a rule transition. */
  rule?: ProjectRuleRecord
  /** Created or resolved proposal when the change touched a proposal. */
  proposal?: ProjectRuleProposal
  /** Ask identifier when action ask_question opened a rule question. */
  askId?: string
  /** Whether rule history entries were capped to the protocol payload limit. */
  truncated: boolean
}
/** Persisted helper preference flags and optional model choice for decisions and project rules. */
export interface DecisionHelperFlags {
  /** Whether the decision helper screens new asks before showing them in Decisions. */
  screen: boolean
  /** Whether the decision helper may return asks to the coding agent (off by default). */
  sendBack: boolean
  /** Who settles an easy-to-undo ask: you (it waits for the person), wait (the recommended choice is picked after easyAfterSeconds, when the agent allowed it), or helper (the decision helper may answer at once; the wait applies when it does not). */
  easyChoices: "you" | "wait" | "helper"
  /** How long an easy-to-undo ask waits for an answer before its recommended choice is picked, from when it was shown. */
  easyAfterSeconds: number
  /** Whether the decision page asks for a short reason after a correction. */
  askWhy: boolean
  /** Whether rule questions and post-reason rule offers are enabled. */
  ruleQuestions: boolean
  /** Optional agent identifier chosen for the decision helper; omitted uses the gateway default. */
  agent?: string
  /** Optional model identifier chosen for the decision helper; omitted uses the agent default. */
  model?: string
}
/** Persisted helper defaults, optional project override, and CAS revision. */
export interface DecisionHelperSettingsState {
  /** All-projects default helper settings for this person. */
  defaults: DecisionHelperFlags
  /** Project-specific override when this project does not inherit defaults. */
  own?: DecisionHelperFlags
  /** Current compare-and-set revision for helper settings in this scope. */
  revision: number
}
/** Keyed change to helper settings applied with compare-and-set on ifRevision. */
export interface DecisionHelperChange {
  /** set updates one boolean flag; setEasyChoices sets who settles easy-to-undo asks and the wait; inherit drops a project override; own forks defaults into a project override; setModel sets helper agent and model; clearModel resets helper model to gateway default. */
  kind: "set" | "setEasyChoices" | "inherit" | "own" | "setModel" | "clearModel"
  /** Setting key to update when kind is set. */
  key?: "screen" | "sendBack" | "askWhy" | "ruleQuestions"
  /** New boolean value when kind is set. */
  value?: boolean
  /** Who settles easy-to-undo asks, when kind is setEasyChoices. */
  easyChoices?: "you" | "wait" | "helper"
  /** The wait before the recommended choice is picked, when kind is setEasyChoices. */
  easyAfterSeconds?: number
  /** Agent identifier when kind is setModel. */
  agent?: string
  /** Model identifier when kind is setModel. */
  model?: string
}
/** Parameters for updating helper settings with compare-and-set on ifRevision. */
export interface DecisionsSetHelperParams {
  /** Project identifier for a project-level override, or omitted for all-projects defaults. */
  projectId?: string
  /** Keyed change to apply. */
  change: DecisionHelperChange
  /** Expected helper settings revision for compare-and-set. */
  ifRevision: number
}
/** Read the caller's decision helper settings. */
export interface DecisionsGetHelperParams {
  /** Project whose settings to read, or omitted for the all-projects defaults. */
  projectId?: string
}
/** Updated helper settings after a committed decisions.setHelper call. */
export interface DecisionsSetHelperResult {
  /** Latest helper settings and incremented revision. */
  helper: DecisionHelperSettingsState
}
/** One note the decision helper keeps about how the person decides. */
export interface DecisionHelperNote {
  /** Unique identifier of the helper note. */
  noteId: string
  /** Note text or pointer to a confirmed project rule. */
  text: string
  /** Short label of where this note was learned. */
  source: string
  /** Project identifier owning this note. */
  projectId?: string
  /** Confirmed project rule identifier when this note became a rule pointer. */
  ruleId?: string
  /** Revision of the confirmed rule pointed to by this note. */
  ruleRev?: number
}
/** One ask returned to a coding agent by the decision helper. */
export interface DecisionHelperReturn {
  /** Session where the ask was returned. */
  sessionId: string
  /** Identifier of the returned ask. */
  askId: string
  /** Question text of the returned ask. */
  question: string
  /** Reason the decision helper sent the ask back. */
  why: string
  /** When the ask was returned, in Unix milliseconds. */
  atMs: number
}
/** One ask answered by the decision helper. */
export interface DecisionHelperAnswered {
  /** Session where the ask was answered. */
  sessionId: string
  /** Identifier of the answered ask. */
  askId: string
  /** Question text of the answered ask. */
  question: string
  /** Choice label picked by the decision helper. */
  choice: string
  /** One-line reason for the helper's choice. */
  reason: string
  /** When the ask was answered, in Unix milliseconds. */
  atMs: number
}
/** Parameters for reading the caller's live decision helper queue. */
export interface DecisionsGetHelperQueueParams {
  /** Optional project identifier filter; omitted returns across all projects. */
  projectId?: string
}
/** Live screening count and helper-returned asks for the caller. */
export interface DecisionsGetHelperQueueResult {
  /** Number of open asks currently being screened by the helper. */
  screening: number
  /** Asks returned by the helper that have not been re-shown anyway. */
  returned: DecisionHelperReturn[]
  /** Asks the helper answered in the last seven days that the person has not changed. */
  answered: DecisionHelperAnswered[]
  /** Whether more returned or answered asks exist than the lists carry. */
  truncated: boolean
}
/** Parameters for re-surfacing a helper-returned ask to the person. */
export interface DecisionsShowAnywayParams {
  /** Session that held the returned ask. */
  sessionId: string
  /** Ask identifier of the helper-returned ask. */
  askId: string
}
/** Freshly surfaced ask re-opened for the person after Show me anyway. */
export interface DecisionsShowAnywayResult {
  /** Re-surfaced ask waiting in Decisions with shownAtMs set. */
  ask: OwnerAsk
}
/** Parameters for deleting one decision helper note owned by the caller. */
export interface DecisionsDeleteHelperNoteParams {
  /** Identifier of the helper note to delete. */
  noteId: string
}
/** Result of deleting a decision helper note. */
export interface DecisionsDeleteHelperNoteResult {
  /** Whether the named note existed and was removed. */
  deleted: boolean
}
/** Recurring guess assumption agents made across settled decisions. */
export interface DecisionAgentGuess {
  /** Guess assumption statement. */
  text: string
  /** Number of settled decisions that relied on this guess. */
  count: number
}
/** Currently open rule question waiting for a person's answer. */
export interface DecisionRuleQuestion {
  /** Session holding the open rule question. */
  sessionId: string
  /** Ask identifier of the open rule question. */
  askId: string
  /** Question text shown to the person. */
  question: string
}
/** Push notification emitted when a project's rules, proposals, or helper settings change so open views refresh. */
export interface RuleChanged {
  /** Project identifier whose rules or proposals changed. */
  projectId: string
  /** Rule identifier affected by the change, when applicable. */
  ruleId?: string
  /** Current revision after the change, or 0 for proposal-only changes. */
  revision: number
}
/** Sessions the authenticated caller owns, newest first, at most 500, and whether that is all of them. */
export interface SessionsListResult {
  /** The caller's sessions, most recently updated first. Ownership is applied before the bound, so another principal's sessions never take a place in it. */
  items: SessionSummary[]
  /** True when `items` names every session the caller has under this list's filter. False when the 500 bound left some out, or when a stored record or summary of the caller's own cannot be read back, which lasts until an operator repairs it. Nobody else's sessions are read to answer a list, so nobody else's damage makes it false. A session missing from a complete list is not there under that filter: deleted, listed under the other filter, or one the gateway has no summary for (nothing was said in it, or its summary was never written). */
  complete: boolean
  /** The gateway's clock when the list was read, in Unix milliseconds. Pair it with when the list arrived to move `runningSinceMs` onto the reader's clock. */
  serverNowMs: number
  /** The shared chats this filter includes, when the peer cache was read. It names every one of them, including when `items` is an incomplete page of the local catalogue. Absent when the cache was not read or could not be read: a shared chat missing from `items` is not then a withdrawal. */
  sharedSessionIds?: string[]
}
/** Where an observation pass resumes: the same incarnation and boundary, then the next descriptor after this creation revision and identity. */
export interface SessionObserveCursor {
  /** Catalogue database incarnation captured with this pass. A later pass starts again when it no longer matches. */
  incarnation: string
  /** Fixed owner head captured when this pass began. A session created after it waits for the next pass. */
  boundary: string
  /** Creation revision of the last descriptor this pass has already returned. */
  creation: string
  /** Session identity of that last descriptor. Compared only when the creation revision is the same. */
  id: string
  /** Whose catalogue this pass is in. Absent is the caller's own. A pass walks the caller's own catalogue, then each group the caller is in, in id order. A cursor naming an owner with boundary 0 starts that owner's catalogue. */
  owner?: WorkOwner
}
/** One page of the caller's session catalogue. Opens no provider. Does not raise the 500-row list. */
export interface SessionsListAllParams {
  /** Observe only archived sessions when true; only unarchived ones when false or absent. The same filter as sessions.list. */
  archived?: boolean
  /** Absent on the first page. Later pages echo the cursor the previous page returned. */
  after?: SessionObserveCursor
}
/** One catalogue page of the caller's summaries, and whether the pass is finished. The page size is the catalogue bound, not a larger sessions.list. */
export interface SessionsListAllResult {
  /** Summaries from this catalogue page whose archived flag is the one asked for, creation order. At most one catalogue page. Deleted rows, rows with no summary, and the other archived flag are left out of this array and still advance the cursor. Ownership is applied before the page is returned. */
  items: SessionSummary[]
  /** True only when this page finishes the pass: every stored summary under the filter, up to the captured head, was returned across the pages. False when further descriptors remain, or when this page cannot say where to resume. A false page is not every stored summary, including when it has no cursor. */
  complete: boolean
  /** Present when complete is false and another page can be asked. Absent when the pass is finished, or when this page cannot resume. */
  next?: SessionObserveCursor
}
/** Look at the screen and point on it, as a message written in the panel allows; or also read the field, type and click, as one sent by holding the keys does. */
export const SessionScreenReach = { Point: "point", All: "all" } as const
export type SessionScreenReach =
  (typeof SessionScreenReach)[keyof typeof SessionScreenReach]
/** What the card holds besides its line: a drawing with steps, departures, choices to pick from, or a click the person is asked about. */
export const SessionScreenBody = {
  Drawing: "drawing",
  Trips: "trips",
  Question: "question",
  Click: "click",
} as const
export type SessionScreenBody = (typeof SessionScreenBody)[keyof typeof SessionScreenBody]
/** The card an agent has on the person's screen, with what it draws and points at. Spots are counted like those in a picture of the screen. */
export interface SessionScreenShown {
  /** Its line as it shows now, cut to fit. */
  text: string
  /** What else it holds. Absent for a line alone. */
  body?: SessionScreenBody
  /** Where Nessa's pointer is, if it shows. */
  at?: ScreenSpot
  /** The marks on the screen. Absent when there are none. */
  marks?: ScreenMark[]
  /** Which step of the drawing shows, from 1. */
  step?: number
  /** Where the person put their guess in the drawing, in its own measure. */
  guess?: number
}
/** The place on the person's screen a message was asked from. */
export interface SessionScreen {
  /** The app that was in front, by its name. */
  app: string
  /** How much of the screen the message lets the agent use. */
  reach: SessionScreenReach
  /** What an agent had on the screen when the person asked. Absent when there was nothing. */
  shown?: SessionScreenShown
  /** What the agent of this chat last wrote for the screen and did not show, such as a line that could not be read. Absent when all of it did. */
  missed?: string[]
}
/** Submit one input; execution and request IDs stay fixed across retries. */
export interface SessionSendParams {
  /** The artifact this message asks the agent about (Ask agent). Kept with the turn and given to the agent each time its prompt is built, with what the chat lists for it then; an artifact the chat no longer lists is given as removed. */
  artifact?: SessionArtifactReference
  /** The button of a view this message presses. The text is that button's answer and the message carries nothing else. */
  press?: SessionViewPress
  /** What the person had in front of them when they held the keys to ask. The gateway asks only the connection that sent this message about that place, only for this turn, and saves none of it. */
  screen?: SessionScreen
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** User message, at most 48 KiB UTF-8, and at most 55296 bytes once written as JSON strings together with what it carries (file paths, upload names and media types, a quoted passage), so a view can show it whole; gateway enforces both. May be blank only when attachments are present. */
  text: string
  /** Images already uploaded into this session, in attachment order; at most 10 MiB in total. Empty for a message of text alone. */
  attachments: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Files on this machine the message points the agent at, in attachment order. Nothing is uploaded for them and nothing is read here. Empty for a message that points at none. */
  files: LinkedFile[]
  /** The person said this message aloud and it was transcribed, rather than typed. Kept on the turn's origin audit record as the client's claim; it changes nothing about how the message is handled. Omitted means typed. */
  spoken?: boolean
  /** The exact waiting question this message answers. A stale or unaddressed question refuses a new submission with stale_permission. Repeat the ID on retries and submit or steer receipt lookup. */
  ifAskId?: string
  /** With ifAskId: the message sends that question back to the agent (Rethink) instead of answering it, and the decision is recorded as returned with the message as its reason. Only a person's answer from the decision page may; refused without ifAskId. Repeat it on retries and receipt lookup. */
  returnsAsk?: true
  /** The already decided question this message follows up on, such as a change of plan. The message settles no waiting question, and is kept as a change on that decision. Refused with ask_not_settled when that question was not decided in this session, and with ifAskId. Repeat it on retries and receipt lookup. */
  followUpOf?: string
  /** With ifAskId and spoken: the live Decisions voice session grant minted by voice.startCall({place: "decisions"}). Cedar decision.settle verifies it is live for this caller. */
  voiceGrantId?: string
  /** Refuse a new send or steer with selection_changed if this selection no longer matches. */
  ifSelection?: SessionExpectedSelection
}
/** Remove an input that has not dispatched. */
export interface TurnsRemoveParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
}
/** Stop one captured turn. A queued turn is withdrawn. The active turn is cancelled without closing the attachment. A finished turn records that nothing was sent. */
export interface TurnsStopParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The captured turn. Stop never substitutes a newer one. */
  turnId: string
}
/** Which command family a read-only receipt lookup names. The lookup does not admit that command. */
export const SessionCommandOperation = {
  Create: "create",
  Submit: "submit",
  Steer: "steer",
  Stop: "stop",
} as const
export type SessionCommandOperation =
  (typeof SessionCommandOperation)[keyof typeof SessionCommandOperation]
/** Durable progress. Attempted means the original effect was authorized and its success was not saved. Ready is creation's terminal. Settled is a submit or stop terminal. */
export const SessionCommandStage = {
  Accepted: "accepted",
  Attempted: "attempted",
  Ready: "ready",
  Settled: "settled",
} as const
export type SessionCommandStage =
  (typeof SessionCommandStage)[keyof typeof SessionCommandStage]
/** What a settled submit or stop did. Absent until the stage is settled. Already final means nothing was sent. No effect means the submit was refused before anything was enqueued or injected; retrying that request answers the same refusal and does not dispatch. Refused after save means the submit saved the turn and then refused before injection; retrying that request answers revoked_after_save and does not inject. Unavailable after save means the submit saved the turn and then could not decide before injection; retrying that request answers unavailable_after_save and does not inject. */
export const SessionCommandOutcome = {
  Dispatched: "dispatched",
  Withdrawn: "withdrawn",
  Cancelled: "cancelled",
  AlreadyFinal: "already_final",
  NoEffect: "no_effect",
  RefusedAfterSave: "refused_after_save",
  UnavailableAfterSave: "unavailable_after_save",
} as const
export type SessionCommandOutcome =
  (typeof SessionCommandOutcome)[keyof typeof SessionCommandOutcome]
/** Non-content progress of one creation, submit, or stop. The request identity, not this object, is the idempotency key. */
export interface SessionCommandReceipt {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Acknowledged progress of that command. */
  stage: SessionCommandStage
  /** Present only when stage is settled. */
  outcome?: SessionCommandOutcome
}
/** Read one command receipt. This writes nothing and does not enqueue, open, withdraw, or cancel. Submit and steer must repeat the original bytes so the fingerprint matches. Create repeats the original selection hints. */
export interface SessionsGetReceiptParams {
  /** Creation hint: the base the create named. */
  base?: SessionBase
  /** Creation hint: what the create started the session with. */
  startsWith?: SessionStart
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  ofRequestId: string
  /** Command family to read. A different family under this request is a conflict. */
  operation: SessionCommandOperation
  /** Required for submit, steer, and stop. The captured turn. */
  turnId?: string
  /** The exact waiting question this message answers. A stale or unaddressed question refuses a new submission with stale_permission. Repeat the ID on retries and submit or steer receipt lookup. */
  ifAskId?: string
  /** With ifAskId: the message sends that question back to the agent (Rethink) instead of answering it, and the decision is recorded as returned with the message as its reason. Only a person's answer from the decision page may; refused without ifAskId. Repeat it on retries and receipt lookup. */
  returnsAsk?: true
  /** The already decided question this message follows up on, such as a change of plan. The message settles no waiting question, and is kept as a change on that decision. Refused with ask_not_settled when that question was not decided in this session, and with ifAskId. Repeat it on retries and receipt lookup. */
  followUpOf?: string
  /** Original submit or steer text. Required for those operations, omitted for create and stop. */
  text?: string
  /** Original submit or steer images, in attachment order. Omitted means an empty list, the same fingerprint as a send that carried none. */
  attachments?: ImageAttachment[]
  /** Original stored file inputs, in order; at most 64 MiB together. Omitted means none. */
  uploads?: UploadedFileAttachment[]
  /** Original submit or steer file paths, in attachment order. Omitted means an empty list, the same fingerprint as a send that carried none. */
  files?: LinkedFile[]
  /** The original submit or steer artifact reference. Omitted means the send named none. */
  artifact?: SessionArtifactReference
  /** The button of a view this message presses. The text is that button's answer and the message carries nothing else. */
  press?: SessionViewPress
  /** Creation hint. Omitted when the original creation named no agent. */
  agent?: string
  /** Creation hint. Omitted when the original creation named no model. */
  model?: string
  /** Creation hint. Omitted when the original creation named no preset. */
  approvalMode?: ApprovalMode
  /** Creation hint. Omitted when the original creation named no environment. */
  environment?: string
  /** Creation hint. Omitted when the original creation named no project. */
  projectId?: string
}
/** Whether a receipt for that request is saved. Found is false when the principal has no such request. A deleted session is refused instead of answering found. */
export interface SessionsGetReceiptResult {
  /** True when this request has saved progress. */
  found: boolean
  /** The request that was looked up. */
  ofRequestId: string
  /** Present when found is true. */
  stage?: SessionCommandStage
  /** Present when the saved stage is settled. */
  outcome?: SessionCommandOutcome
}
/** A settled refusal of sessions.setModel or sessions.setAgent, independent of the diagnostic error code. An unresolved selection carries no such evidence. */
export interface SessionSelectionErrorDetails {
  /** The outcome saved against this selection request. */
  selectionOutcome: SessionSelectionOutcome
}
/** The selection did not apply and the same request will return the saved refusal. */
export const SessionSelectionOutcome = { NotApplied: "notApplied" } as const
export type SessionSelectionOutcome =
  (typeof SessionSelectionOutcome)[keyof typeof SessionSelectionOutcome]
/** Whether a failed permission answer left the domain review pending, consumed it, or could not prove either state. */
export const SessionPermissionSelectionState = {
  Pending: "pending",
  Consumed: "consumed",
  Unknown: "unknown",
} as const
export type SessionPermissionSelectionState =
  (typeof SessionPermissionSelectionState)[keyof typeof SessionPermissionSelectionState]
/** Typed review state attached to a failed reviews.answer response. This state is independent of the diagnostic error code. */
export interface SessionPermissionAnswerErrorDetails {
  /** Authoritative knowledge of whether the reviewed option was selected. */
  selectionState: SessionPermissionSelectionState
}
/** Choose one option from the exact pending permission. */
export interface ReviewsAnswerParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** The review's key, as the view lists it. Refused with stale_permission when the review waiting under these identities has another. */
  reviewId: string
  /** Pending permission identity. */
  permissionId: string
  /** Exact provider-offered option identity. */
  optionId: string
}
/** Read one range of what a waiting review shows: the UTF-8 JSON of its SessionPermission, from the live owner of the review. A surface reads from 0 until totalBytes, checks the whole is that long, and offers no answer until it has. Refused with stale_permission once the view no longer lists the review. */
export interface ReviewsReadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The review's key, as the view lists it. */
  reviewId: string
  /** First byte of the range: 0, or less than the review's length. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the review. */
  maxBytes: number
}
/** Read one range of all a waiting question asks: the UTF-8 JSON of its SessionQuestion, from the agent's live invocation. A surface reads from 0 until totalBytes, checks the whole is that long, and offers no answer until it has. Refused with stale_permission once the view no longer lists the question. */
export interface QuestionsReadParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The question's key, as the view lists it. */
  questionSetId: string
  /** First byte of the range: 0, or less than the question's length. */
  offset: number
  /** Most bytes to answer with. The answer carries fewer only at the end of the question. */
  maxBytes: number
}
/** One range of what a waiting review shows. Assemble the ranges, check the whole is totalBytes long, is UTF-8 and is the SessionPermission of the review asked for, then show it. */
export interface ReviewsReadResult {
  /** First byte of this range, as asked. */
  offset: number
  /** Length of the whole review, in UTF-8 bytes. */
  totalBytes: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, and fewer only when the review ends first. */
  data: string
}
/** One range of all a waiting question asks. Assemble the ranges, check the whole is totalBytes long, is UTF-8 and is the SessionQuestion of the question asked for, then show it. */
export interface QuestionsReadResult {
  /** First byte of this range, as asked. */
  offset: number
  /** Length of the whole question, in UTF-8 bytes. */
  totalBytes: number
  /** The range's bytes, standard base64 with padding: at most maxBytes, and fewer only when the question ends first. */
  data: string
}
/** Cancel one permission review with a caller reason. */
export interface ReviewsCancelParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** The review's key, as the view lists it. Refused with stale_permission when the review waiting under these identities has another. */
  reviewId: string
  /** Pending permission identity. */
  permissionId: string
  /** Reason recorded with authenticated caller attribution. */
  reason: string
}
/** Close the live provider context while retaining session history. */
export interface SessionsCloseParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Archive or unarchive a session: whether sessions.list shows it by default. Nothing is stopped or removed, and a new message unarchives it. */
export interface SessionsArchiveParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Put a view beside a session, or change what is said of the one there. A plugin puts one of its own there, which must name the place focus in its manifest. A person puts one of Nessa's own there: simulator, with the simulator's id as at. Any other view is answered not_supported. A session has at most 8, and one more is refused plugin_limit_reached. applied is false when it already said the same. Kept in memory: a gateway that starts again has none. */
export interface SessionsSetCompanionParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Which of the plugin's views. */
  view: string
  /** What the page shows, in the plugin's own words. The page is told it in nessa/app-context. */
  at?: string
  /** What it is called, such as a phone's name. */
  title: string
  /** How it is doing now, in a few words. Absent when there is nothing to say. */
  status?: string
  /** How much of what the view lends the session's agent may use. Absent is everything. */
  lends?: CompanionLends
}
/** Take a view away from beside a session. applied is false when it was not there, or showed something else than at. A plugin takes away only its own. */
export interface SessionsRemoveCompanionParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The plugin whose view it is. A plugin leaves it out, since it can name only itself. A person leaves it out for a view of Nessa's own. */
  pluginId?: string
  /** Which view. */
  view: string
  /** Take it away only while this is what it shows. Leave it out to take it away whatever it shows. */
  at?: string
}
/** Press a control of a timer an agent shows in a session. revision_moved when the timer is no longer the one that was shown. */
export interface TimersPressParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The view, kept through every change. */
  viewId: string
  /** The revision of the timer the person saw. */
  ifRevision: number
  /** pause, resume and cancel act before its end. undo brings a cancelled one back while it is open. more gives one that rang five minutes, done puts it away, and restart runs it again for its whole length. */
  control: "pause" | "resume" | "cancel" | "undo" | "more" | "done" | "restart"
}
/** Rename a session: the title sessions.list and a read show from now on. A later message does not rename it back. applied is false when it already has that title, and for a session nothing was said in, which has no title to change. */
export interface SessionsRenameParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The new title: one line, with no whitespace at either end and no run of more than one whitespace character. Anything else is refused invalid_request; normalize before sending. */
  title: string
}
/** Read what a session's agents asked its owner with ask_owner, and what became of each: the owner's alone, as the ask on a list row is. */
export interface SessionsListDecisionsParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Pause, or resume, auto-pick on one waiting decision: the owner's alone. A paused one waits for the owner however long it takes. */
export interface DecisionsSetAutoPickParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The waiting ask. */
  askId: string
  /** True pauses it, false resumes it, counting from when it was shown. */
  paused: boolean
}
/** Whether it changed: false when the ask is no longer waiting, or was already so. */
export interface DecisionsSetAutoPickResult {
  /** True when the pause or resume was kept. */
  applied: boolean
}
/** A session's decisions asked of the caller, newest first: read from the newest 100 the gateway keeps. Every decision is kept until the session is deleted. */
export interface SessionsListDecisionsResult {
  /** Newest first, by when each was asked. */
  items: OwnerDecision[]
  /** False when the session keeps older decisions than this answer read. */
  complete: boolean
}
/** Delete a session permanently: stop it, ask its agent to delete the agent's own session, record who deleted it, and erase its history, uploads and summary. The artifacts made in it stay unless deleteArtifacts is true. Audit evidence is retained. The identity is never reused: its owner's later commands on it answer session_deleted, except deleting it again, and anyone else is told session_not_found. A repeat of the deciding request — the same principal, surface and requestId — is answered applied true, any other delete by its owner applied false, and the deciding request asked again with another deleteArtifacts is refused request_reused; either repeat first carries on an erasure that has not finished. session_erase_incomplete and audit_unavailable mean the session is deleted and its erasure did not finish; deleting again, and each gateway start, tries again. Any other error from a delete means only that it is not known whether the session was deleted: list it, or delete again. */
export interface SessionsDeleteParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the artifacts of the session's owner that no other session shows are deleted with it. Absent is false: they stay in the Library. */
  deleteArtifacts?: boolean
}
/** Stable acknowledgement of one submitted input. */
export interface SessionReceipt {
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Accepted or recovered submission state. */
  disposition: SessionDisposition
}
/** Atomically replace the complete waiting order. All current waiting execution IDs must appear once; steering retains priority over ordinary queued input. */
export interface SessionsReorderTurnsParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Identity of this deliberate control action; an uncertain acknowledgement requires a fresh read, not replay. */
  requestId: string
  /** Exact desired full waiting order, including steering inputs. Running invocations are excluded. */
  turnIds: string[]
}
/** Applied or unchanged order, or a rejected stale queue/steering-priority conflict. Rejections leave the queue unchanged. */
export const SessionReorderOutcome = {
  Applied: "applied",
  Unchanged: "unchanged",
  QueueChanged: "queue_changed",
  PriorityConflict: "priority_conflict",
} as const
export type SessionReorderOutcome =
  (typeof SessionReorderOutcome)[keyof typeof SessionReorderOutcome]
/** Acknowledgement of one atomic queue reorder control. */
export interface SessionsReorderTurnsResult {
  /** Identity of this deliberate control action; an uncertain acknowledgement requires a fresh read, not replay. */
  requestId: string
  /** Whether the whole requested order was accepted. */
  outcome: SessionReorderOutcome
}
/** The session's latest lease as its records fold. A lease is the recorded permission for one environment to run this session's agent with named limits; every run of the agent has one. A lease this gateway cannot read is shown as unreadable with nothing else claimed about it. */
export interface SessionLease {
  /** live: the agent may run. ending: an end was decided and cleanup is awaited. ended: cleanup was confirmed. interrupted: cleanup was not confirmed within its deadline, so the agent's environment is not known to be released. refused: no lease was granted and nothing ran; refusal says why. unreadable: a record of this lease is of a kind this gateway cannot read. */
  state: "live" | "ending" | "ended" | "interrupted" | "refused" | "unreadable"
  /** Which issuance of this session's leases this is, counting refused ones; absent when not known. */
  revision?: number
  /** Where the agent runs. here: the gateway's own machine, the only place this build grants a lease (ADR 1417). ssh and peer are leases an older build granted on another computer, an SSH host or a paired machine, and are read only in a lease's history. org_sandbox: the team chat's own sandbox in its organization's cloud (ADR 1705); one lease is one turn there. */
  environment?: "here" | "ssh" | "peer" | "boat" | "org_sandbox"
  /** The machine the agent runs on: for ssh, the OpenSSH destination as config.json names it; for peer, `peer:` and the paired environment's device key in lowercase hex. Present exactly when environment is ssh or peer. */
  host?: string
  /** The sandbox granted, or for a refused lease the one asked for. harness_default: whatever the agent's harness encloses by default, configured by nothing Nessa sets, and nothing more. none: nothing encloses what runs beyond the account the environment runs as. */
  sandbox?: "harness_default" | "none"
  /** Why the lease is ending or ended: the first cause recorded. revoked: the grant it ran under was withdrawn, including this gateway's enablement of the launch its agent was started for (the agent was retired, disabled, or enabled for a changed launch), which ends the agent once idle. lost: the environment no longer held it, for example because the gateway started again or the connection to it was lost. idle: the agent sat idle with nobody following the session, past limits.agentIdleSeconds, and the gateway stopped it; the session stays open and the next message starts the agent again, resuming its provider session. */
  cause?: "stopped" | "closed" | "revoked" | "expired" | "lost" | "idle"
  /** What the environment reported releasing, once it has: confirmed, released cooperatively; forced, released by forced termination; not_held, the environment holds nothing for the lease, though whether something started under it before the environment last started outlived it is not known. On an interrupted lease this is the evidence that arrived after its deadline. */
  cleanup?: "confirmed" | "forced" | "not_held"
  /** Why the lease was refused. sandbox_unavailable: the sandbox asked for is not one both the agent's binding and the environment can enforce. environment_unreachable: the environment could not be reached, or did not answer in time. environment_version_mismatch: the copy of this build the environment holds, where the gateway installs it, speaks another lease protocol, so nothing was sent to it. environment_busy: the environment is serving another connection, or the organization's paired environments already run as many agent leases or commands as config.json limits.organizationLeases and limits.organizationCommands allow. agent_unavailable: the environment cannot run this session's agent. environment_platform_unsupported: the environment had no copy of this build, and runs on a system or processor this build has no copy for (its own executable, or the release build of it for that platform), so nothing was installed or sent. environment_install_failed: the environment had no copy of this build, and installing one failed: the release build for its platform could not be downloaded or was not the one pinned, or what arrived did not match what was sent, did not run there, or could not be stored; nothing was sent. */
  refusal?:
    | "sandbox_unavailable"
    | "environment_unreachable"
    | "environment_version_mismatch"
    | "environment_busy"
    | "agent_unavailable"
    | "environment_platform_unsupported"
    | "environment_install_failed"
  /** Events that arrived after the lease ended and were dropped rather than applied. */
  droppedEvents: number
  /** Commands the agent started under this lease that have not yet ended; absent when none. Present only on a live or ending lease. */
  commands?: number
}
/** Runtime configuration selected by the gateway composition for this session. */
export interface SessionRuntime {
  /** Configured model identifier. */
  model: string
  /** Configured agent provider name. */
  provider: string
  /** Working directory on the gateway host, not the client filesystem. */
  workspace: string
  /** Session agent identity. */
  agent: string
  /** Catalog display name. */
  modelName: string
  /** Catalog context-window ceiling. */
  contextWindowTokens: number
  /** Catalog reasoning capability. */
  reasoning: boolean
}
/** Which local decision a notice records. review is a declined review. hook is a permission-review hook that stopped the turn or closed the session. deadline is a deadline that settled its review. question is a question of the agent's that a person answered or declined. The four may share one decimal id. */
export const SessionNoticeKind = {
  Review: "review",
  Hook: "hook",
  Deadline: "deadline",
  Question: "question",
} as const
export type SessionNoticeKind = (typeof SessionNoticeKind)[keyof typeof SessionNoticeKind]
/** The question nobody answered in time, which the deadline refused. */
export interface SessionSkippedAsk {
  /** The tool call the question was about, which names its entry in tools when that is still shown. */
  toolId: string
  /** The tool as the review named it. */
  toolName: string
}
/** A question of the agent's that was answered or declined, as it was asked, with what was chosen. Here a key is a question's place among questions and a value is an option's place among its options, both from zero: they only join choices to what was offered, and are not the agent's own. Words that would not fit a view end in an ellipsis. */
export interface SessionAnsweredAsk {
  /** The agent's own framing of why it asked. */
  message: string
  /** What was asked, with every option it offered, in the order the agent asked it. */
  questions: SessionAsked[]
  /** What the person chose. A question with no entry here, or with an empty one, was skipped; none at all is a person declining to answer. */
  choices: SessionQuestionChoice[]
}
/** One ordered observation fragment in a bounded execution projection; offsets may have gaps. */
export interface SessionPart {
  /** Zero-based SDK observation offset within the owning execution, used to preserve order. */
  offset: number
  /** Text, exposed thought content, a tool call, or a Nessa-owned runtime notice. A tool call is one part however many updates it has, at its first update's offset; its current state is its entry in tools. */
  kind: "text" | "thought" | "tool" | "local_notice"
  /** Exact text for text, thought, or local notice observations; empty for a tool call. Adjacent streamed chunks of one kind are joined into one part, so its only bound is the frame's. */
  text: string
  /** The tool call's identity, which names its entry in tools; empty otherwise. */
  toolId: string
  /** Decimal identity of a local notice; empty otherwise. A review notice uses the declined-review id. A hook notice and a deadline notice use the permission id. A question notice uses the place it was answered at in its turn, because an adapter may name a question in any words. Those identities are independent, so one decimal may name each of them; noticeKind says which decision it is. */
  noticeId: string
  /** Which local decision this notice is. Absent on every part that is not a local notice. */
  noticeKind?: SessionNoticeKind
  /** What was asked, on a deadline notice whose deadline refused it. Absent on every other part. */
  skipped?: SessionSkippedAsk
  /** What was asked and what was chosen, on a question notice. Absent on every other part. */
  answered?: SessionAnsweredAsk
  /** Opaque provider message identity; only fragments with the same identity may be combined. */
  messageId?: string
}
/** What a review asks the person to allow: running a tool (tool) — the agent's tool call, or a tool an MCP App asked to call on its own server — or an MCP App sending one message in the session as them (message; mcpApps.sendMessage, where toolName is the app's own tool and argumentsJson is {"text": …}, the message exactly as it would be sent). The agent's reviews are always tool. */
export const SessionPermissionAsk = { Tool: "tool", Message: "message" } as const
export type SessionPermissionAsk =
  (typeof SessionPermissionAsk)[keyof typeof SessionPermissionAsk]
/** What a browser review asks. site is the site a remembered allow would cover, exactly as the gateway saves it. sites lists, for browser_tabs, the sites whose tabs the agent would see. tab and document name the tab and the page the step is checked against. url is the page browser_navigate would open, without query or fragment. steps are browser_act's steps in order. */
export interface SessionBrowserAsk {
  /** The browser tool asked for. */
  tool: SessionBrowserTool
  /** The site a remembered allow would cover. */
  site?: string
  /** For browser_tabs: the sites whose tabs would be shown. */
  sites?: string[]
  /** The tab the step is about. */
  tab?: string
  /** The page the step is checked against. */
  document?: string
  /** For browser_navigate and browser_act: the effect's request id, under which the host keeps what the card showed. */
  request?: string
  /** For browser_navigate: the page to open, without query or fragment. */
  url?: string
  /** For browser_act: the steps, in order. */
  steps?: SessionBrowserStep[]
  /** For browser_read, browser_screenshot and browser_tabs: the tabs the agent would be shown, as the gateway's tab listing gives them. */
  tabs?: SessionBrowserTab[]
  /** Tabs the agent would also be shown that tabs leaves out. */
  tabsOmitted?: number
}
/** One tab a browser card shows: its cleaned title, at most 120 characters, and its site. */
export interface SessionBrowserTab {
  /** The tab's cleaned title, clipped. */
  title: string
  /** The tab's site. */
  site: string
}
/** One of Nessa's browser tools. */
export const SessionBrowserTool = {
  BrowserTabs: "browser_tabs",
  BrowserRead: "browser_read",
  BrowserScreenshot: "browser_screenshot",
  BrowserNavigate: "browser_navigate",
  BrowserAct: "browser_act",
} as const
export type SessionBrowserTool =
  (typeof SessionBrowserTool)[keyof typeof SessionBrowserTool]
/** One browser_act step. element is the element number from the agent's last read. text is what would be typed or chosen, at most 120 characters, omitted counting the characters left out. key is the key a press sends. deltaY is a scroll's pixels, positive down. */
export interface SessionBrowserStep {
  /** What the step does. */
  kind: SessionBrowserStepKind
  /** The element number from the last read. */
  element?: number
  /** What would be typed or chosen, clipped. */
  text?: string
  /** Characters of text left out. */
  omitted?: number
  /** The key a press sends. */
  key?: string
  /** A scroll's pixels, positive down. */
  deltaY?: number
}
/** What a browser_act step does. */
export const SessionBrowserStepKind = {
  Click: "click",
  Type: "type",
  Press: "press",
  Scroll: "scroll",
  Select: "select",
  WaitForLoad: "waitForLoad",
} as const
export type SessionBrowserStepKind =
  (typeof SessionBrowserStepKind)[keyof typeof SessionBrowserStepKind]
/** Who asked for a review: the session's agent (harness), or an MCP App (app), asking to call a tool of its own server or to send a message as the person (ask). The agent's approval mode never applies to an app's review. */
export const SessionPermissionOriginKind = {
  Harness: "harness",
  McpApp: "mcpApp",
} as const
export type SessionPermissionOriginKind =
  (typeof SessionPermissionOriginKind)[keyof typeof SessionPermissionOriginKind]
/** Who asked for this review. For harness, the review's turnId and toolId are the agent's tool call being reviewed. For mcpApp, they are the app's identity — the tool call whose UI it is, which has normally finished — and server and tool name the tool the app asked to call, or for a message (ask: message) the app's own server and tool (required for mcpApp, absent for harness). A harness review is shown only while its execution runs; an app review while the app waits on it, whatever its tool call's state. Answer either kind with reviews.answer or reviews.cancel. */
export interface SessionPermissionOrigin {
  /** Who asked. */
  kind: SessionPermissionOriginKind
  /** For mcpApp: the app's server, on which the tool would be called. */
  server?: string
  /** For mcpApp: the tool the app asked to call, the review's toolName. */
  tool?: string
}
/** One answer a question offers: the value recorded, and the label read. */
export interface SessionAnswerOption {
  /** Exact value recorded when this option is chosen. */
  value: string
  /** Text shown to whoever answers. */
  label: string
  /** Secondary text, where the agent supplied any. */
  description?: string | null
}
/** One question, and what may be answered to it. */
export interface SessionAsked {
  /** Key the answer is correlated back under. */
  key: string
  /** What is being asked. */
  prompt: string
  /** Short label for the question, where the agent supplied one. */
  header?: string | null
  /** Whether several options may be chosen rather than one. */
  multiSelect: boolean
  /** Whether an answer in the answerer's own words is accepted. */
  freeText: boolean
  /** Whether an answer must choose at least one of this question's options; own words alone do not satisfy it. Declining the whole ask is still possible. */
  required: boolean
  /** What may be chosen, in the order the agent offered it. */
  options: SessionAnswerOption[]
}
/** A question the agent is waiting on an answer to, with all it asks, as questions.read reads it for one entry of a view. Nothing is authorised by answering; the agent simply cannot continue that path until it hears back. */
export interface SessionQuestion {
  /** The key the view lists it under. An answer names it, so a question whose identities are reused is never answered by mistake. */
  questionSetId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** Identity the answer names. */
  questionId: string
  /** The agent's own framing of why it is asking. */
  message: string
  /** What is being asked, in the order the agent asked it. */
  questions: SessionAsked[]
}
/** What was chosen for one question. Both parts may be absent, which is how a question is skipped. */
export interface SessionQuestionChoice {
  /** The question this answers. */
  key: string
  /** Option values chosen, which the question must have offered. */
  values: string[]
  /** Words of the answerer's own, only where the question invited them. */
  ownWords?: string | null
}
/** Answer one question the agent asked, or decline to answer it. */
export interface QuestionsAnswerParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Stable invocation identifier retained for retries of one logical message, at most 256 UTF-8 bytes. */
  turnId: string
  /** The question's key, as the view lists it. Refused with stale_permission when the question waiting under these identities has another. */
  questionSetId: string
  /** The ask being answered. */
  questionId: string
  /** What was chosen. Null declines the question, which is an answer the agent is told. */
  choices?: SessionQuestionChoice[] | null
}
/** Change a session approval preset using the native harness boundary; existing reviews are not answered by this command. */
export interface SessionsSetApprovalModeParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Preset requested for this session. */
  mode: ApprovalMode
}
/** Durably committed choice or typed refusal. */
export interface SessionsSetApprovalModeResult {
  /** Original action identifier. */
  requestId: string
  /** Preset durably committed by this command. */
  mode: ApprovalMode
}
/** A change in progress or awaiting recovery; the committed mode remains separate. */
export interface ApprovalModeChange {
  /** Correlated action identifier. */
  requestId: string
  /** Requested preset, kept separate from the committed mode during recovery. */
  requestedMode: ApprovalMode
  /** Turn admission state. */
  status: "changing" | "recovery_required"
}
/** Fixed target page after a downloaded checkpoint. */
export interface RecordPageRequest {
  /** Exact authorized receiver and physical stream identity. */
  scope: RecordScope
  /** Last downloaded position, as canonical unsigned decimal. */
  after: string
  /** Captured committed head for this pass, as canonical unsigned decimal. */
  target: string
  /** Maximum returned records, from one through the product bound. */
  maxRecords: number
  /** Maximum aggregate decoded physical payload bytes. */
  maxPayloadBytes: number
  /** Maximum decoded bytes in one physical record. */
  maxRecordBytes: number
}
/** One physical record; payload is canonical padded RFC 4648 base64. */
export interface RecordWireRecord {
  /** Dense physical position, starting at one. */
  position: string
  /** Immutable physical record identity. */
  id: string
  /** Canonical padded RFC 4648 base64 physical payload. */
  payload: string
}
/** Read a committed physical head under fresh receiver authority. */
export interface SessionsGetRecordsHeadParams {
  /** Session selected under authenticated ownership. */
  sessionId: string
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
  /** Trusted receiver binding selector; the actual physical scope is returned by the authenticated head read. */
  receiverId: string
}
/** Committed head for the exact requested scope. */
export interface SessionsGetRecordsHeadResult {
  /** Exact scope for this committed head. */
  scope: RecordScope
  /** Committed terminal physical position, as canonical unsigned decimal. */
  head: string
}
/** Read a bounded page through a captured terminal target. */
export interface SessionsListRecordsParams {
  /** Session selected under authenticated ownership. */
  sessionId: string
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
  /** Bounded fixed-target page request. */
  request: RecordPageRequest
}
/** Echoed request and bounded physical records. */
export interface SessionsListRecordsResult {
  /** Exact request echoed by the source. */
  request: RecordPageRequest
  /** One through sixteen contiguous physical records, validated before encoding. */
  items: RecordWireRecord[]
}
/** Typed refusal for bounded authorized record reads; transport loss is not a delivery acknowledgement. */
export const RecordReadErrorCode = {
  InvalidRequest: "invalid_request",
  NotSignedIn: "not_signed_in",
  NotAllowed: "not_allowed",
  WrongOwner: "wrong_owner",
  WrongReceiver: "wrong_receiver",
  StaleEpoch: "stale_epoch",
  Unverifiable: "unverifiable",
  IdentityChanged: "identity_changed",
  HistoryPruned: "history_pruned",
  RecordTooLarge: "record_too_large",
  TooLarge: "too_large",
  Busy: "busy",
  ReadTimeout: "read_timeout",
  SourcePreparing: "source_preparing",
} as const
export type RecordReadErrorCode =
  (typeof RecordReadErrorCode)[keyof typeof RecordReadErrorCode]
/** Stable creation-order key; absence conveys no deletion. */
export interface CatalogueEntryKey {
  /** Creation revision of this stable identity. */
  creation: string
  /** Stable owner catalogue identity; text is preserved unchanged. */
  id: string
}
/** Current catalogue descriptor or explicit retained deletion marker. */
export interface CatalogueDescriptor {
  /** Stable creation-order identity of this descriptor. */
  key: CatalogueEntryKey
  /** Current committed revision, possibly newer than the captured pass boundary. */
  revision: string
  /** Explicit retained deletion marker for this identity. */
  deleted: boolean
}
/** Saved finite pass; the receiver owns durable progress and validates echoed correlation. */
export interface CataloguePass {
  /** Exact authorized owner scope saved with this finite pass. */
  scope: RecordScope
  /** Last fully completed owner revision. */
  completed: string
  /** Fixed head captured when this finite pass began. */
  boundary: string
  /** Last committed stable key; omitted before the first page. */
  after?: CatalogueEntryKey
  /** Positive receiver generation; delayed responses must match the saved pass. */
  generation: string
}
/** Bounded creation-order descriptor request. */
export interface CatalogueManifestRequest {
  /** Saved finite pass whose boundary and cursor select the next descriptors. */
  pass: CataloguePass
  /** Maximum manifest entries; sync-engine owns the accepted bound. */
  maxEntries: number
}
/** Discover catalogue scope and head after fresh authenticated owner admission. */
export interface SessionsGetCatalogHeadParams {
  /** Server-bound receiver identity requesting this owner catalogue. */
  receiverId: string
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
}
/** Server-selected owner stream, physical incarnation, and head. */
export interface SessionsGetCatalogHeadResult {
  /** Server-selected authorized owner scope, including current incarnation. */
  scope: RecordScope
  /** Current catalogue head as this receiver sees it: the latest revision among the sessions granted to it and its own grant changes. It moves on a grant, a revoke or a change to a granted session, never on the owner's other work. */
  head: string
}
/** Read a bounded manifest under exact freshly authorized scope. */
export interface SessionsListCatalogParams {
  /** Saved finite pass and requested descriptor count. */
  request: CatalogueManifestRequest
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
}
/** Exact echoed request and current descriptors in stable creation order. */
export interface SessionsListCatalogResult {
  /** Returned request evidence retained for receiver core correlation. */
  request: CatalogueManifestRequest
  /** Current descriptors returned in stable creation order. */
  items: CatalogueDescriptor[]
  /** Whether eligible descriptors remain beyond this page. */
  hasMore: boolean
}
/** Resolve current value at the descriptor key and at least its revision. */
export interface SessionsGetCatalogEntryParams {
  /** Saved finite pass authorizing this descriptor resolution. */
  pass: CataloguePass
  /** Manifest descriptor naming the key and minimum revision to resolve. */
  descriptor: CatalogueDescriptor
  /** Maximum decoded payload bytes; sync-engine owns the accepted bound. */
  maxPayloadBytes: number
  /** Positive current numeric receiver binding epoch. */
  accessEpoch: string
}
/** Exact request correlation and current equal-or-newer value; no truncation. */
export interface SessionsGetCatalogEntryResult {
  /** Returned pass evidence retained for receiver correlation. */
  pass: CataloguePass
  /** Returned requested descriptor evidence retained for receiver correlation. */
  descriptor: CatalogueDescriptor
  /** Current descriptor corresponding to the returned value or deletion marker. */
  entry: CatalogueDescriptor
  /** Base64 current metadata payload; empty for a retained deletion marker. */
  payload: string
}
/** Typed catalogue admission, source, capacity, and transport refusals. */
export const CatalogueReadErrorCode = {
  InvalidRequest: "invalid_request",
  NotSignedIn: "not_signed_in",
  NotAllowed: "not_allowed",
  WrongOwner: "wrong_owner",
  WrongReceiver: "wrong_receiver",
  StaleEpoch: "stale_epoch",
  Unverifiable: "unverifiable",
  IdentityChanged: "identity_changed",
  SourceUnavailable: "source_unavailable",
  OversizedEntry: "oversized_entry",
  ReadTimeout: "read_timeout",
  TooLarge: "too_large",
  Busy: "busy",
} as const
export type CatalogueReadErrorCode =
  (typeof CatalogueReadErrorCode)[keyof typeof CatalogueReadErrorCode]
/** Follow one session's view, without opening its agent. It is told whole at once and again each time what it shows changes. While a long history is still being read, what was read so far is told with more: true. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface SessionsFollowViewParams {
  followId: FollowId
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Follow the caller's list of sessions. A fresh start has every row, last changed first; then each row that changes or leaves. What runs and what other gateways share is told beside the rows, whole on every open and again where it differs. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface SessionsFollowListParams {
  followId: FollowId
  /** The place of the last change taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
  /** Follow only archived sessions when true; only unarchived ones when false or absent. */
  archived?: boolean
}
/** Follow how one message stands until it is finished for good, without opening its agent. It is told at once and again when it changes. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface TurnsFollowViewParams {
  followId: FollowId
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The turn that sent the message. */
  turnId: string
}
/** working: the message waits its turn, runs, or will go on after a restart or a usage limit. waiting_for_person: the session waits for a person to allow something or to answer. ended: nothing of the message goes on. */
export const TurnState = {
  Working: "working",
  WaitingForPerson: "waiting_for_person",
  Ended: "ended",
} as const
export type TurnState = (typeof TurnState)[keyof typeof TurnState]
/** How a message ended. output_limit and request_limit: the agent stopped at a limit, so what it said may be cut short. */
export const TurnOutcome = {
  Completed: "completed",
  OutputLimit: "output_limit",
  RequestLimit: "request_limit",
  Refused: "refused",
  Cancelled: "cancelled",
  Failed: "failed",
} as const
export type TurnOutcome = (typeof TurnOutcome)[keyof typeof TurnOutcome]
/** How the message stands. A text too long for one frame comes in several changes, in order, each with a part of it and more: true on all but the last. A change that comes with whole: true starts over. */
export interface TurnFollowed {
  state: TurnState
  /** Once ended, the turn that gave the answer. It is another one than the followed turn when the message went on after a restart or a usage limit, or was given to a turn that was running. */
  turnId?: string
  /** Once ended, how. */
  outcome?: TurnOutcome
  /** Once ended, what the agent said after its last tool call. Absent when it said nothing. */
  text?: string
}
/** The session's current view, read after a committed or live change. Replace what was held with it. */
export interface SessionViewFollowed {
  /** Where this view stands. Following again from here misses nothing. */
  cursor: SessionViewCursor
  /** The same bounded replacement sessions.get returns. */
  view: SessionView
}
/** One session of this gateway as a list keeps it: what it is called, the last thing said in it, and when. What runs in it is told beside the rows. */
export interface SessionRow {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Name the gateway derived from the session's first message, or the one a person renamed it to, the same one its view carries; null when none is on record. */
  title: string | null
  /** The last thing said in the session, as one line of plain text, or null when there is none on record. */
  preview: string | null
  /** When the session was created, in Unix milliseconds, as its creator requested it. */
  createdAtMs: number
  /** When something was last said in the session, in Unix milliseconds; the creation time until then. */
  updatedAtMs: number
  /** Somebody archived the session and nothing has been said in it since. */
  archived: boolean
  /** The project the session was created in, one projects.list returns. Absent for a session in no project. */
  projectId?: string
  /** The question an agent in the session asked its owner with ask_owner, waiting for an answer. A person's next message in the session is the answer and removes it; a later ask replaces it. Absent when nothing is asked. */
  ask?: OwnerAsk
}
/** What a session of the list is doing: an open one, or one whose timer rang. */
export interface SessionLive {
  sessionId: string
  /** The session is open on this gateway and an invocation is in progress. */
  running: boolean
  /** When the running turn started, in Unix milliseconds on the gateway's clock. Present exactly while `running` is true; read from the same scheduling edge. Move it onto the reader's clock with the list's `serverNowMs`. */
  runningSinceMs?: number
  /** How far the agent is through the plan it published for its newest turn. Absent until it publishes one for that turn, and while the session is not open on this gateway. */
  plan?: SessionPlanProgress
  /** The questions the session's live agent waits on its owner to answer, oldest first: the same entries its view lists. Read what each asks with questions.read. Absent or empty while the session is not open on this gateway, and for a reader who is not its owner. */
  questions?: SessionQuestionEntry[]
  /** Its timers that rang in the last hour, oldest first, until the person puts them away or the chat goes on. */
  rings?: SessionRing[]
}
/** Every listed session that runs, has a plan for its newest turn or waits for an answer, in parts. One that no part names does none of these. */
export interface SessionsLive {
  /** Which part this is, from 0. */
  part: number
  /** How many parts what is live come in now. Another number than before drops every part held. */
  of: number
  /** The gateway's clock when this part was told, in Unix milliseconds. Pair it with when the frame arrived to move `runningSinceMs` onto the reader's clock. */
  serverNowMs: number
  sessions: SessionLive[]
}
/** The sessions other gateways share with the caller, in parts. A row of this gateway goes before a shared one of the same id. */
export interface SessionsShared {
  /** Which part this is, from 0. */
  part: number
  /** How many parts the shared sessions come in now. Another number than before drops every part held. */
  of: number
  /** False while another gateway could not be read: keep what was held of the shared sessions and add these. The gateway looks again. */
  complete: boolean
  sessions: SessionSummary[]
}
/** One change of the session list: rows, one that left, or a part of what is live or shared. */
export interface SessionsListFollowed {
  /** Rows to put in place by sessionId. Many in a fresh start, then one for each change. */
  rows?: SessionRow[]
  /** A session to take out of the rows: deleted, archived the other way, moved to an owner the caller does not reach, or no longer the caller's to see. One not held is ignored. */
  removed?: string
  /** What the listed sessions are doing. */
  live?: SessionsLive
  /** The sessions other gateways share with the caller. */
  shared?: SessionsShared
}
/** What becomes of a note once it is saved. record_only saves it with its author and never hands it to the model by itself. next_turn saves it pending and hands it to the model, labelled with its author, with the next turn a person starts with sessions.send while the agent is idle: never with a steer, a turn queued behind another, or an app's message. That turn takes at most 8 notes, the oldest first, and only those whose author still holds the right to leave them, checked as the turn is admitted; a note whose author's grant was revoked or lowered below comment is retired permission_lost instead, and one still pending 24 hours after it was accepted is retired expired. */
export const SessionMessageDelivery = {
  RecordOnly: "record_only",
  NextTurn: "next_turn",
} as const
export type SessionMessageDelivery =
  (typeof SessionMessageDelivery)[keyof typeof SessionMessageDelivery]
/** Where a saved note stands. recorded is a record_only note: saved, with nothing waiting to deliver it, and it stays recorded. pending is a next_turn note waiting for a turn to take it. assigned is a next_turn note a turn took, named by turnId; it is never pending again, whatever becomes of that turn. retired is a next_turn note no turn will take, for retiredReason. */
export const SessionMessageState = {
  Recorded: "recorded",
  Pending: "pending",
  Assigned: "assigned",
  Retired: "retired",
} as const
export type SessionMessageState =
  (typeof SessionMessageState)[keyof typeof SessionMessageState]
/** Why a next_turn note was retired. expired: it was still pending 24 hours after it was accepted. permission_lost: when a turn was admitted, its author's grant had been revoked or lowered below comment. withdrawn: Nessa left it for a feature of its own (an issue comment for the issue's lead thread) and took it back before a turn took it, because the thread no longer leads that issue; the issue's new lead is told instead. */
export const SessionMessageRetiredReason = {
  Expired: "expired",
  PermissionLost: "permission_lost",
  Withdrawn: "withdrawn",
} as const
export type SessionMessageRetiredReason =
  (typeof SessionMessageRetiredReason)[keyof typeof SessionMessageRetiredReason]
/** The plan a session shows. At most 64 steps, and at most 16384 bytes of steps encoded. */
export interface SessionAgentPlan {
  /** The call that set the plan, as turnId/toolId. A new call is a new version: a reader that hid one version shows the next. */
  version: string
  /** The turn that set the plan. */
  turnId: string
  /** The plan's steps, in order. */
  steps: SessionPlanStep[]
  /** The plan's turn, or a later one, is still running or queued. */
  running: boolean
}
/** One step of an agent's plan, its text and note trimmed. */
export interface SessionPlanStep {
  /** What the step is, one line. */
  text: string
  /** pending: not started. in_progress: being worked on. done. failed: could not be done. skipped: the agent decided not to do it. */
  status: "pending" | "in_progress" | "done" | "failed" | "skipped"
  /** Why the step failed or was skipped, one line. */
  note?: string
}
/** A button of an agent's view that a message presses: stored with the turn and named to the agent beside the message, whose text is the button's answer. Taken only while the view is open at this version, else view_changed. */
export interface SessionViewPress {
  /** The view, kept through every change. */
  viewId: string
  /** The version the person had on screen. */
  version: string
  /** The button's id. */
  action: string
  /** For kind message: the text the card showed, when it was not the agent's. The turn read back leaves it out, since the view carries it. */
  words?: string
}
/** One button of an agent's view. */
export interface SessionViewAction {
  /** The button's id. */
  id: string
  /** What the button says. */
  label: string
  /** The text of the message that pressing it sends. */
  answer: string
  /** Whether the window sends the message to its address first, with messages.send. */
  sends?: boolean
}
/** A message the agent wrote for somebody, for the person to approve. */
export interface SessionMessageDraft {
  /** Who it is for. */
  to: string
  /** The number or address it goes to, when the agent knows it. */
  address?: string
  /** Its subject, for an email. */
  subject?: string
  /** The message as it will be sent. */
  text: string
}
/** A key the agent asked for, for the person to give or not. */
export interface SessionKeyAsk {
  /** The name the agent will use it by. */
  name: string
  /** Whose key it is. */
  service: string
  /** What the agent needs it for, in its words. */
  why: string
}
/** A small card an agent shows in the chat, on the turn that first showed it. */
export interface SessionAgentView {
  /** The view, kept through every change. */
  viewId: string
  /** Which showing of the view this is. The first number counts what the agent made of it. The second counts the presses on that whose turn has ended, so it is 0 until a button was pressed. */
  version: string
  /** open: a button can be pressed. answered: one was, and the turn it started is not over. ended: the agent settled it, and it never opens again. */
  state: "open" | "answered" | "ended"
  /** The button pressed, while answered. */
  pressed?: string
  /** For kind message: the text to show in place of the agent's, from the last press on this version of the message. Absent when none changed it. */
  words?: string
  /** What the card is. message carries message; timer carries timer, and clock while the gateway keeps it; key carries key; page carries page; checks carries checks; figure carries figure; weather carries weather; flight carries flight. */
  kind: "message" | "timer" | "key" | "page" | "checks" | "figure" | "weather" | "flight"
  /** For kind message. */
  message?: SessionMessageDraft
  /** For kind timer. */
  timer?: SessionTimerFacts
  /** For kind timer: how it stands. Absent when the gateway no longer keeps the timer. */
  clock?: SessionViewClock
  /** For kind key. */
  key?: SessionKeyAsk
  /** For kind page. */
  page?: SessionPageAsk
  /** For kind checks. */
  checks?: SessionPullAsk
  /** For kind figure. */
  figure?: SessionFigureFacts
  /** For kind weather. */
  weather?: SessionWeather
  /** For kind flight. */
  flight?: SessionFlight
  /** Its buttons, the main one first. Absent when it has none. */
  actions?: SessionViewAction[]
  /** What the card shows in one sentence, for a place that cannot draw it. */
  fallback: string
}
/** The pull request a card is about. It names it only: a window reads its title and checks with github.getPull. */
export interface SessionPullAsk {
  /** Repository full name in owner/repo form. */
  repository: string
  /** Pull request number within its repository. */
  number: number
}
/** One number that answers the person, in the agent's words. */
export interface SessionFigureFacts {
  /** The number with its unit, as people write it. */
  value: string
  /** What the number is. */
  label: string
  /** When it holds. */
  period?: string
  /** Who says so. */
  source?: string
}
/** The weather of one place over some hours, as the agent read it. A window works out from its own clock which hour it is and when it is over. */
export interface SessionWeather {
  /** Where: Vancouver. */
  place: string
  /** What the temperatures are in. */
  unit: "C" | "F"
  /** In order of time. */
  hours: SessionWeatherHour[]
}
/** One time of a weather card. */
export interface SessionWeatherHour {
  /** A whole hour on the clock of the place, with its offset. */
  at: string
  /** In whole degrees of the card's unit. */
  temperature: number
  /** What it is like then. */
  sky: "clear" | "cloudy" | "drizzle" | "rain" | "heavy_rain" | "snow"
}
/** One flight, as the agent read it. A window works out the time left from its own clock, and never says it landed unless status does. */
export interface SessionFlight {
  /** Who is on it, when it is not the person. */
  who?: string
  /** The flight's number: AC 121. */
  number: string
  /** Where it leaves. */
  from: SessionAirport
  /** Where it lands. */
  to: SessionAirport
  /** When it leaves, on the clock there, with its offset. */
  departs: string
  /** When it lands, on the clock there, with its offset. */
  lands: string
  /** The gate the person needs: B22. */
  gate?: string
  /** How it stands. */
  status: "on_time" | "delayed" | "landed" | "cancelled"
}
/** An airport of a flight card. */
export interface SessionAirport {
  /** Its three letters: YVR. */
  code: string
  /** Its city. */
  city: string
}
/** A small page an agent made. A window draws it apart from everything else, with no network and no way to act for the person. */
export interface SessionPageAsk {
  /** The artifact the page is kept in. */
  artifactId: ArtifactId
  /** What the page is. */
  title: string
  /** How much room it takes. */
  height: "short" | "medium" | "tall"
  /** The page as it was when the agent showed it. */
  file?: SessionPageFile
}
/** The one version of a page that a card shows. */
export interface SessionPageFile {
  /** Its file name. */
  name: string
  /** Which version of the artifact it is. */
  version: ArtifactVersion
  /** What it is read by. */
  digest: string
  /** Its bytes. */
  size: number
}
/** The timer an agent was asked for. */
export interface SessionTimerFacts {
  /** What it is for. */
  label: string
  /** How long it runs. */
  seconds: number
}
/** How a timer stands on the gateway's clock. Move its times onto the reader's clock with the view's `serverNowMs`. */
export interface SessionViewClock {
  /** Only the gateway says finished. A window that reaches zero shows zero until it is told. */
  state: "running" | "paused" | "cancelled" | "finished"
  /** Goes back as ifRevision with a press. */
  revision: number
  /** How long the timer runs in all. */
  lengthMs: number
  /** When a running timer ends, or a finished one was due, in Unix milliseconds on the gateway. */
  endsAtMs?: number
  /** What a paused or cancelled timer has left. */
  leftMs?: number
  /** Until when a cancelled timer can be brought back, or a finished one is up. Absent once the chat went on. */
  openUntilMs?: number
}
/** One timer's clock, apart from the view that shows it. */
export interface SessionTimerClock {
  /** The view whose timer it is. */
  viewId: string
  /** How the timer stands. */
  clock: SessionViewClock
}
/** A timer that rang and that the person has not put away. */
export interface SessionRing {
  /** The view, kept through every change. */
  viewId: string
  /** What it is for. */
  label: string
  /** When it was due, in Unix milliseconds on the gateway. The same timer rings again only for a later one. */
  dueAtMs: number
}
/** One saved record this read could not apply. The transcript draws one line for it, after the turn named by afterTurnId, and that line is where a future report action attaches. */
export interface SessionUnreadable {
  /** The record's physical position, as a decimal with no leading zero. */
  id: string
  /** The last turn accepted when the record was skipped, so the line is shown after that turn; absent when none had been. */
  afterTurnId?: string
}
/** One note left in the session, as everyone who reads it sees it. A note is not a turn and not the person's message: show it apart from the turns, with its author. */
export interface SessionNote {
  /** The session's own name for the note, as its receipt gave it. */
  messageId: string
  /** What the note says, exactly as it was left. */
  text: string
  /** When the note was accepted, in milliseconds since the Unix epoch, on the gateway's clock. */
  acceptedAtMs: number
  /** What it was left for. */
  delivery: SessionMessageDelivery
  /** Where it stands. */
  deliveryState: SessionMessageState
  /** The turn that took it; present exactly when deliveryState is assigned. */
  turnId?: string
  /** Why it was retired; present exactly when deliveryState is retired. */
  retiredReason?: SessionMessageRetiredReason
  /** The last turn the session had accepted when the note was, so it is shown after that turn; absent when it was left before any turn. */
  afterTurnId?: string
  /** Who left it. */
  author: SessionNoteAuthor
}
/** owner: the session's owner. grant: a share grant holder. agent: another turn's agent. */
export const SessionNoteAuthorKind = {
  Owner: "owner",
  Grant: "grant",
  Agent: "agent",
} as const
export type SessionNoteAuthorKind =
  (typeof SessionNoteAuthorKind)[keyof typeof SessionNoteAuthorKind]
/** Under which authority a note was left, and from which surface: the label it carries in the transcript and to the model. */
export interface SessionNoteAuthor {
  /** Under which authority. */
  kind: SessionNoteAuthorKind
  /** The verified surface it was left from. */
  surface: string
  /** The person who left it through a share of the session, by principal id. Absent for every other note. */
  person?: string
  /** That person's display name, read from the reader's organization registry as the view was read. Absent when the registry holds no name for them. */
  personName?: string
  /** True when that person is the one reading this view, so a client names them as itself. Absent otherwise. */
  you?: boolean
  /** The verified source turn when kind is agent. */
  agent?: SessionAgentSource
}
/** A point after which the session's agent ran in a new agent session that had not seen the turns before it: a switch to another agent or model (sessions.setAgent), a restart on the same agent and model after it refused to reopen its saved agent session (sessions.startFresh), or the fork the session began as (sessions.fork). The first turn after it was given those turns as text. Show it as a line in the transcript, after the turn it follows. */
export interface SessionHandoff {
  /** The session's own name for the handoff. */
  handoffId: string
  /** A switch to another agent or model, a restart in a new agent session of the same agent and model, or the fork the session began as. */
  kind: "switch" | "restart" | "fork"
  /** When it was recorded, in milliseconds since the Unix epoch, on the gateway's clock. */
  atMs: number
  /** The last turn the session held when it was recorded, which it is shown after; absent before any turn, as a fork always is. */
  afterTurnId?: string
  /** A switch's agent and model before it; present exactly for a switch. */
  from?: SessionHandoffAgent
  /** A switch's agent and model after it, or the agent and model a restart went on under; present exactly for a switch and a restart. */
  to?: SessionHandoffAgent
  /** A fork's copied turns, oldest first, shown before everything the session said itself. Absent for a switch, and when the view left them all out. */
  turns?: SessionCarriedTurn[]
  /** Copied turns left out, by the copy's own bounds or by this view's; absent when none were. */
  omittedTurns?: number
}
/** An agent and model a switch left or went to. */
export interface SessionHandoffAgent {
  /** The agent, as agents.list names it; absent when the history's provider is one this gateway has no agent for. */
  agent?: string
  /** The model, as the agent's catalog names it. */
  model: string
}
/** One turn a fork copied, as the new session's agent was given it: what was said, and the agent's final reply. Text only. */
export interface SessionCarriedTurn {
  agent?: SessionAgentSource
  /** The installed plugin that wrote this turn's input, by its app id. Absent when none did. */
  plugin?: string
  /** What was said in the turn, when it said anything in text. */
  said?: string
  /** The agent's final reply, when it gave one. */
  reply?: string
}
/** Leave a note in one session (sessions.addNote). A note is saved with its author, the caller's principal and surface and the authority it was admitted under, and starts or steers no turn: a next_turn note waits for the next turn a person starts (see SessionMessageDelivery). The session's owner leaves one from its own surfaces; a paired device needs a comment or drive grant on that session, and is refused not_allowed under a read grant and session_not_found where it holds none. The same requestId with the same text and delivery, from the same surface under the same authority, answers the first receipt unchanged, however long after; any other note under that requestId is refused request_reused. A session keeps at most 1024 notes, and one author (a principal under one authority) leaves at most 20 in any 60 seconds; past either it is refused note_limit_reached and nothing is saved. At most 64 next_turn notes wait for a turn at once, not counting one past its 24 hours, which the next turn retires; past that a next_turn note is refused note_limit_reached too. A deleted session refuses it session_deleted. */
export interface SessionsAddNoteParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** What the note says: 1 to 8192 bytes, not all blank, kept exactly as given. */
  text: string
  /** What becomes of the note once it is saved. */
  delivery: SessionMessageDelivery
}
/** The receipt of a saved note. A retry of the same request answers the same note, where it stands then. */
export interface SessionMessageReceipt {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The session's own name for the note, made when it was accepted. */
  messageId: string
  /** When the note was accepted, in milliseconds since the Unix epoch, on the gateway's clock. */
  acceptedAtMs: number
  /** Where the note stands now. */
  deliveryState: SessionMessageState
  /** The turn that took the note; present exactly when deliveryState is assigned. */
  turnId?: string
  /** Why the note was retired; present exactly when deliveryState is retired. */
  retiredReason?: SessionMessageRetiredReason
}
/** Read where the caller's own note stands (sessions.getNote), by the requestId it was left under. This writes nothing. It is admitted as sessions.addNote is, so a paired device needs a comment or drive grant; it finds notes by principal and requestId, so a device signed in as its owner finds the owner's notes and those of the owner's other devices, and never another principal's. */
export interface SessionsGetNoteParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  ofRequestId: string
}
/** Whether the caller left a saved note under that request, and where it stands. found is false when it left no note that is saved yet. After a sessions.addNote that failed, a note can still be saved by a later write, so false does not make a new note safe: send the same requestId again, which saves it at most once. */
export interface SessionsGetNoteResult {
  /** True when a saved note answers this request. */
  found: boolean
  /** The request that was looked up. */
  ofRequestId: string
  /** Present when found is true. */
  messageId?: string
  /** Present when found is true. */
  acceptedAtMs?: number
  /** Present when found is true. */
  deliveryState?: SessionMessageState
  /** The turn that took the note; present exactly when deliveryState is assigned. */
  turnId?: string
  /** Why the note was retired; present exactly when deliveryState is retired. */
  retiredReason?: SessionMessageRetiredReason
}
/** Whether a remembered rule allows or denies the tool. */
export const PermissionRuleEffect = { Allow: "allow", Deny: "deny" } as const
export type PermissionRuleEffect =
  (typeof PermissionRuleEffect)[keyof typeof PermissionRuleEffect]
/** What a remembered rule covers. command is one command, letter for letter. reading and changes are files in one folder and below. site is one web host. tool is every use of the named tool. */
export const PermissionRuleReach = {
  Tool: "tool",
  Command: "command",
  Reading: "reading",
  Changes: "changes",
  Site: "site",
} as const
export type PermissionRuleReach =
  (typeof PermissionRuleReach)[keyof typeof PermissionRuleReach]
/** One remembered rule in one workspace, granted by the owner: one command, one folder, one site, or one tool. */
export interface PermissionRule {
  /** Stable rule id. A replacement keeps it. */
  ruleId: string
  /** Revision of this rule. The audit records the one that answered. */
  revision: string
  /** Workspace path the rule is scoped to. */
  workspace: string
  /** Harness the rule applies to. */
  source: "claude" | "codex"
  /** Tool name the rule answers. */
  tool: string
  /** What kind of thing the rule covers. */
  reach: PermissionRuleReach
  /** The command, folder or site the rule covers, by reach. Absent when reach is tool. */
  target?: string
  /** Allow or deny. */
  effect: PermissionRuleEffect
}
/** List the owner's remembered permission rules. */
export interface PermissionRulesListParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** The valid remembered rules, in the order they were stored. */
export interface PermissionRulesListResult {
  /** Original action identifier. */
  requestId: string
  /** Rules the owner can revoke. */
  items: PermissionRule[]
}
/** Revoke one remembered permission rule. */
export interface PermissionRulesRevokeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The rule to delete. */
  ruleId: string
}
/** Whether a rule with that id was deleted. */
export interface PermissionRulesRevokeResult {
  /** Original action identifier. */
  requestId: string
  /** True when a rule was deleted. False when none had this id. */
  applied: boolean
}
/** One review waiting on a person. */
export interface PermissionReviewNotice {
  /** Session the review belongs to. */
  sessionId: string
  /** Execution that owns the review. */
  turnId: string
  /** Pending permission identity. */
  permissionId: string
  /** Tool the review named. */
  tool: string
  /** The session's name as sessions.list shows it, read when this set was published, so a notice can name a session the client has not listed yet. Omitted when none is on record. */
  title?: string
}
/** The reviews still waiting. A later event replaces this one; an empty list means none are waiting. */
export interface PermissionReviewWaiting {
  /** Waiting reviews, oldest first, at most 128. */
  reviews: PermissionReviewNotice[]
}
/** Committed semantic facts. A scheduling start is distinct from queued input; tool state is provider observation, not proof of physical effects; turn end is local settlement. */
export const SessionEventKind = {
  TurnAccepted: "turn.accepted",
  TurnStarted: "turn.started",
  TurnEnded: "turn.ended",
  ToolUpdated: "tool.updated",
  StateChanged: "state.changed",
} as const
export type SessionEventKind = (typeof SessionEventKind)[keyof typeof SessionEventKind]
/** One saved fact of a session: what happened, without prompts, thinking, or a tool's arguments and results. */
export interface SessionEvent {
  /** The event's own identity, the same each time it is told. */
  id: string
  /** The semantic event kind. */
  kind: SessionEventKind
  /** Execution this fact belongs to, when any. */
  turnId?: string
  /** Provider tool identity within its execution, when any. */
  toolId?: string
  /** Tool name when observed, bounded metadata only. */
  name?: string
  /** Observed lifecycle or tool status. */
  status?: string
  /** Local settlement outcome; this is not a provider acknowledgement. */
  outcome?:
    "completed" | "output_limit" | "request_limit" | "refused" | "cancelled" | "failed"
}
/** Follow what happens in one session, without opening its agent: each saved event once and in order. A history with a part that can't be read ends the follow for good. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface SessionsFollowParams {
  followId: FollowId
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The place of the last event taken. Without it, or when it no longer counts, the follow begins with a fresh start. */
  after?: FollowPlace
  /** Where a fresh start begins. first: at the session's first event. Without it, after the last event saved now. */
  from?: "first"
  /** The kinds of events to be told. Without it, every kind. */
  kinds?: SessionEventKind[]
}
/** Select a model on the current agent. A live change follows provider timing. A handoff carries earlier turns into a new agent session and takes effect on the next turn. */
export interface SessionsSetModelParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Exact model identifier within the session provider. */
  model: string
  /** The agent expected to run this session. A different agent is refused with selection_changed. */
  agent?: string
}
/** Go on in a new agent session of the session's own agent and model, after the agent refused to reopen its saved agent session (lifecycle failure context_not_restored). The new agent session is given the session's earlier turns as text with its next message, and the transcript shows a handoff line of kind restart. Refused invalid_request unless the session's attachment failed with context_not_restored. applied is false when no new agent session was opened, and the session is as it was. */
export interface SessionsStartFreshParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** How far the session's own worktree is with getting ready. Read each time. */
export interface SessionsGetSetupParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Allow or refuse the commands that get a repository's worktrees ready. The answer holds for the whole repository. A yes holds for worktrees made after it, and for these commands only. */
export interface SessionsAnswerSetupParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The commands the person was shown. When the repository needs others by now, nothing is kept. */
  commands: string[]
  /** Whether they may run. */
  allows: boolean
}
/** Get the session's own worktree ready again after that failed. */
export interface SessionsRetrySetupParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Close what is said about the setup that failed. Nothing runs. */
export interface SessionsCloseSetupParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** asks: a person has to allow the commands first. Nothing runs by itself after done or failed. */
export const SessionWorktreeSetupState = {
  Asks: "asks",
  Running: "running",
  Done: "done",
  Failed: "failed",
} as const
export type SessionWorktreeSetupState =
  (typeof SessionWorktreeSetupState)[keyof typeof SessionWorktreeSetupState]
/** Why a command failed. lock_file_old: the lock file doesn't fit the packages the project asks for. nessa_stopped: the gateway stopped while it ran. */
export const SessionWorktreeSetupCause = {
  ToolMissing: "tool_missing",
  LockFileOld: "lock_file_old",
  NoNetwork: "no_network",
  DiskFull: "disk_full",
  TookTooLong: "took_too_long",
  NessaStopped: "nessa_stopped",
  Unknown: "unknown",
} as const
export type SessionWorktreeSetupCause =
  (typeof SessionWorktreeSetupCause)[keyof typeof SessionWorktreeSetupCause]
/** How far a worktree is with getting ready. */
export interface SessionWorktreeSetup {
  /** Where it is: waiting for the person's answer, running, ready, or stopped by a command that failed. */
  state: SessionWorktreeSetupState
  /** What runs, one after the other. */
  commands: string[]
  /** Which command runs or failed. Present while running and when failed. */
  step?: number
  /** Present when failed. */
  cause?: SessionWorktreeSetupCause
  /** The end of what the command that failed said. Present when failed and it said something. */
  said?: string
}
/** How far the session's own worktree is. */
export interface SessionsGetSetupResult {
  /** Absent when the session has no worktree of its own on this machine, when nothing is known to get ready, or when a person said no. */
  setup?: SessionWorktreeSetup
}
/** What became of it. Only done changed something. other_commands: the repository needs other commands than the ones answered. turned_off: these commands are not allowed any more. */
export const SessionWorktreeSetupOutcome = {
  Done: "done",
  NothingToAsk: "nothing_to_ask",
  OtherCommands: "other_commands",
  NotFailed: "not_failed",
  TurnedOff: "turned_off",
} as const
export type SessionWorktreeSetupOutcome =
  (typeof SessionWorktreeSetupOutcome)[keyof typeof SessionWorktreeSetupOutcome]
/** What became of it. */
export interface SessionsSetupResult {
  /** The requestId of the command. */
  requestId: string
  outcome: SessionWorktreeSetupOutcome
}
/** Where the work of a session that has a worktree of its own stands. Read from Git each time. */
export interface SessionsGetWorkParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Bring the work in the session's own worktree onto the branch it started from. Open changes are committed on the session's own branch first. When the project's folder is on that branch, its files move along. Nothing a person has open is overwritten. Refused turn_running while the session, or a thread that shares its worktree, works. */
export interface SessionsAddWorkParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Take back what sessions.addWork brought last, and nothing else. Commits made since stay, and the session's own branch keeps the work, so it can be added again. Refused turn_running while the session, or a thread that shares its worktree, works. */
export interface SessionsUndoWorkParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
}
/** Where the work in a session's own worktree stands. */
export interface SessionWorkStanding {
  /** The branch the session started from, which its work goes onto. */
  into: string
  /** There is work that is not on that branch. */
  canAdd: boolean
  /** The last thing that happened to that branch from here was that work was added. */
  canUndo: boolean
  /** The session's agent is combining the work with what others changed on that branch. When it is done and nothing is left open, Nessa adds the work by itself. */
  combining: boolean
  /** The first files the agent has not combined, though its turn is over. sessions.addWork asks it again. Paths from the top of the repository. */
  unsolved: string[]
}
/** Where the session's work stands. */
export interface SessionsGetWorkResult {
  /** Absent when the session has no worktree of its own on this machine. */
  work?: SessionWorkStanding
}
/** What became of the work. Only done changed the branch it goes onto. conflict: other changes to the same lines are on it, and the session's agent could not be asked to combine them. combining: the same, and it was asked; sessions.getWork says how it goes. open_edits: files with open edits, or files Git does not know, are in the way in the project's folder. other_repository: the worktree holds another repository. worktree_unfinished and project_unfinished: Git has not finished something there, such as a merge. worktree_unreadable: not all of the worktree could be read. worktree_on_other_branch: the worktree is not on the session's own branch. branch_in_use: another folder than the project's is on the branch. branch_moving: others kept working on it, such as another session whose work was being added. being_set_up: Nessa is still getting the worktree ready. */
export const SessionWorkOutcome = {
  Done: "done",
  NothingNew: "nothing_new",
  NothingToUndo: "nothing_to_undo",
  NoWorktree: "no_worktree",
  OtherRepository: "other_repository",
  WorktreeUnfinished: "worktree_unfinished",
  WorktreeUnreadable: "worktree_unreadable",
  WorktreeOnOtherBranch: "worktree_on_other_branch",
  Conflict: "conflict",
  Combining: "combining",
  OpenEdits: "open_edits",
  BranchGone: "branch_gone",
  BranchInUse: "branch_in_use",
  BranchMoving: "branch_moving",
  ProjectUnfinished: "project_unfinished",
  BeingSetUp: "being_set_up",
} as const
export type SessionWorkOutcome =
  (typeof SessionWorkOutcome)[keyof typeof SessionWorkOutcome]
/** What became of the work. */
export interface SessionsWorkResult {
  /** The requestId of the command. */
  requestId: string
  outcome: SessionWorkOutcome
  /** The first files that are in the way, for conflict, combining and open_edits. Paths from the top of the repository. */
  files: string[]
  /** True when more files are in the way. */
  truncated: boolean
}
/** Carry the session on under another agent, in a new agent session of it that is given the session's earlier turns as text with its next message; the transcript shows a handoff line where it happened. Refused busy while a turn runs or waits; refused invalid_request for the agent the session already runs on (use sessions.setModel). applied is false when the switch was not made, and the session stays on its agent. */
export interface SessionsSetAgentParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The agent to carry on under, as agents.list names it. */
  agent: string
  /** Exact model identifier within that agent's catalog. */
  model: string
}
/** Start a new session from a copy of another's turns, on the same agent, model, approval preset and environment. The new session's agent is given the copied turns as text with its first message, and its transcript shows them first. Idempotent for a retry of one request; the session identity is the caller's, as for sessions.create. */
export interface SessionsForkParams {
  /** The new session, a fresh canonical lowercase hyphenated UUID. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The session to copy, which must be the caller's own. */
  sourceSessionId: string
  /** What the new session is called, as sessions.rename takes a title. Omitted, it has the source's title. A retry of the request does not change it. */
  title?: string
  /** Make it a side chat of the source: its agent is given the copied turns, and its view names the source as `sideOf` and shows only what is said in it. No list names it; the source's view does, as `sideSession`, to the person who made it. It is deleted with the source, and when the source is archived. A person has one of a session at a time, and a side chat has none: another is refused. An archived session takes none. Made by an app it is an ordinary session, which lists name and which outlives its source. Omitted, it is false. A retry of the request does not change it. */
  side?: boolean
}
/** Durably confirmed model and approval preset, with native effect timing. */
export interface SessionsSetModelResult {
  /** Original action identifier. */
  requestId: string
  /** Exact model identifier within the session provider. */
  model: string
  /** Approval preset acknowledged with the model selection. */
  approvalMode: ApprovalMode
  /** Native boundary at which this selection takes effect. */
  effect: ModelChangeEffect
}
/** The native harness boundary at which acknowledged settings affect work. This does not relabel an already running turn. */
export const ModelChangeEffect = {
  SubsequentResponses: "subsequentResponses",
  NextTurn: "nextTurn",
} as const
export type ModelChangeEffect = (typeof ModelChangeEffect)[keyof typeof ModelChangeEffect]
/** A model change in progress or awaiting recovery; the last confirmed model remains separate. */
export interface ModelChange {
  /** Correlated action identifier. */
  requestId: string
  /** Turn admission state. */
  status: "changing" | "recovery_required"
  /** Exact model identifier within the session provider. */
  requestedModel: string
}
/** One project as a list names it: where its sessions' agents work and what a new session in it starts with (agent, model, approval preset). Its notes are listed so a twin can carry them; its resources are paths on this gateway, told to its agents and not listed. */
export interface Project {
  /** Who owns the project and every session in it: a person or a group. */
  owner: WorkOwner
  /** The project's id: ch_ and ten base32 characters the gateway chose. */
  projectId: string
  /** What the project is called. */
  name: string
  /** The absolute folder its sessions' agents work in, resolved. */
  folder: string
  /** The gateway made the folder, under its projects folder, because none was chosen. False for a chosen folder. */
  folderMade: boolean
  /** The agent a new session in the project starts on. */
  agent: string | null
  /** The model a new session in the project starts on. */
  model: string | null
  /** The preset a new session in the project starts with. */
  approvalMode: ApprovalMode
  /** The person's notes, told to every agent in the project; empty for none. They never change after the project is made, so a twin made with them says the same. */
  notes: string
  /** When the project was made, in Unix milliseconds. */
  createdAtMs: number
  /** Stable main-agent session identity. Opening a project uses this session while coordinatorOn; New thread uses another identity. */
  coordinatorSessionId: string | null
  /** Whether the project's coordinator is on; a project starts with it on unless projects.create said otherwise. Off keeps coordinatorSessionId and its threads, but the project is not opened at that session; on again, the same session is its coordinator (projects.setCoordinator). */
  coordinatorOn: boolean
  /** Whether a session an agent starts here works in a copy of its own, on a branch of its own; a project starts with it on. One with twinOf has it off, and turning it on there answers not_allowed. The copy is not made when the folder is not a Git repository, has work no commit has, or is too large: the session then works where the one that started it does. */
  ownBranches: boolean
  /** Where the project's new sessions start, and its twins on Cloud Boxes. Only projects.setHome changes it. */
  place: ProjectPlace
  /** The root project this one is a twin of, as projects.create was told; null for any other project. */
  twinOf: ProjectTwinOf | null
}
/** A project's project on one Cloud Box: the box, by its id in this gateway's Cloud Box store, and the project that box's gateway made. */
export interface ProjectTwin {
  /** The Cloud Box's id: a lowercase hyphenated UUID. */
  box: string
  /** The project on that box's gateway. */
  project: string
}
/** Where a project's new sessions start. A project with no recorded place is here, at version 0, with no twins. */
export interface ProjectPlace {
  /** Raised by one each time projects.setHome changes the place; projects.setHome takes it as ifRevision. */
  revision: number
  /** The Cloud Box new sessions start on, one of twins; null starts them on this gateway. */
  homeBox: string | null
  /** The project's twins, at most one a box, in box order. A twin stays listed when new agent sessions move away from its box. At most x-channelRules.maxTwins. */
  twins: ProjectTwin[]
}
/** The root a twin project was made for: the gateway that holds it and its project there. */
export interface ProjectTwinOf {
  /** The root gateway's id, as the caller knows it; no control characters. At most x-channelRules.maxTwinGatewayBytes. */
  gateway: string
  /** The root project on that gateway. */
  project: string
  /** The root's coordinatorSessionId, which the twin takes as its own: a project's coordinator chat is one session id on every place. Omitted, the twin has a coordinator id of its own. */
  coordinator?: string
  /** The one session this project was made for, when the root's session moved here with a folder of its own. New sessions of the root don't start in it. Omitted, the project is the root's twin. */
  session?: string
}
/** Make a project (projects.create). Repeating the same requestId with the same project answers the project it made; with another, request_reused. The folder is the one path a request may name, and only here: a session names its project, never a folder. */
export interface ProjectsCreateParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** What the project is called: trimmed, 1 to x-channelRules.maxNameChars characters, no control characters. */
  name: string
  /** An existing absolute folder the project's agents work in. Omitted, the gateway makes one under its projects folder, named by the project's id. */
  folder?: string
  /** The agent a new session in the project starts on. */
  agent: string
  /** The model a new session in the project starts on. */
  model: string
  /** The preset a new session in the project starts with; default ask. */
  approvalMode?: ApprovalMode
  /** Notes every agent in the project is told; omitted is none. */
  notes?: string
  /** Existing absolute files and folders to attach, none twice, at most x-channelRules.maxResourceBytes of paths in all; omitted is none. */
  resources?: string[]
  /** Whether the project starts with a coordinator; omitted is true. It can be switched later (projects.setCoordinator), so a retry is not told apart by it. */
  coordinator?: boolean
  /** Where the new project takes its issues from; omitted is nessa. A GitHub repository is resolved first and stored with the project, so the project is never listed without it. Ignored on a retry of the same requestId: the result says what was stored. */
  issues?: IssueSource
  /** The root project this one is made as a twin of; omitted is none. A retry of the same requestId must name the same root. */
  twinOf?: ProjectTwinOf
  /** Who owns the project and every session in it: the caller or a group they are in. Omitted is the caller. Everyone in a group's closure reaches a project it owns. */
  owner?: WorkOwner
}
/** The project projects.create made, or made earlier under the same requestId. */
export interface ProjectsCreateResult {
  project: Project
  /** The project's issue source as stored, when it has one other than nessa. */
  issues?: IssueSourceView
}
/** Turn a project's coordinator on or off (projects.setCoordinator). Off keeps its main session and its threads; the project is no longer opened at it. On again, the same session is its coordinator. A project the caller may not change is refused not_allowed. */
export interface ProjectsSetCoordinatorParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The made project to change. */
  projectId: string
  /** Whether its coordinator is on from now. */
  on: boolean
}
/** The project as projects.setCoordinator left it. */
export interface ProjectsSetCoordinatorResult {
  project: Project
}
/** Choose whether a session an agent starts in this project works on a branch of its own (projects.setOwnBranches). It holds for sessions made from now; the others stay where they are. A project the caller may not change is refused not_allowed. */
export interface ProjectsSetOwnBranchesParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The made project to change. */
  projectId: string
  /** Whether new threads get a branch of their own from now. */
  on: boolean
}
/** The project as projects.setOwnBranches left it. */
export interface ProjectsSetOwnBranchesResult {
  project: Project
}
/** Choose the agent and model a project's new sessions start on (projects.setDefaults). Sessions already made keep theirs. Only an agent the gateway offers and a model that agent admits are taken, and in a team's project only a model the team's key lists; anything else is refused invalid_request and nothing changes. A project the caller may not change is refused not_allowed. */
export interface ProjectsSetDefaultsParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The made project to change. */
  projectId: string
  /** The agent a new session in the project starts on. */
  agent: string
  /** The model a new session in the project starts on. */
  model: string
}
/** The project as projects.setDefaults left it. */
export interface ProjectsSetDefaultsResult {
  project: Project
}
/** Choose where a project's new sessions start (projects.setHome): here, or the project's twin on one of this gateway's Cloud Boxes. Sessions already started stay where they are. Taken only from ifRevision (revision_moved otherwise), and to a box only while this gateway holds it being made or made (box_not_found otherwise). A box that is some project's home cannot be deleted. A project the caller may not change is refused not_allowed. */
export interface ProjectsSetHomeParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The project to change: default, or a made one. */
  projectId: string
  /** The place version the caller last read. */
  ifRevision: number
  /** The twin new sessions start on, which becomes one of the project's twins, replacing any earlier twin on the same box; null starts them here. */
  home: ProjectTwin | null
}
/** The project as projects.setHome left it. */
export interface ProjectsSetHomeResult {
  project: Project
}
/** Pack a project's folder to copy it into the project's twin on a Cloud Box (projects.packFolder). In a Git work tree it holds the files Git would carry (tracked, and untracked ones not ignored), the ignored ones that hold secrets by their name, such as .env (not on Windows), and the .git folder, unless that passes x-channelRules.maxCopyBytes, when .git is left out; elsewhere every file. Only regular files: links are left behind. The pack replaces the project's last one. Taken only from the project's owner, as projects.setHome is. */
export interface ProjectsPackFolderParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The project whose folder to pack: default, or a made one. */
  projectId: string
}
/** A packed folder: a gzipped tar of its files. */
export interface ProjectFolderPack {
  /** Its bytes, at most x-channelRules.maxCopyBytes. */
  size: number
  /** sha256: and the lowercase hexadecimal SHA-256 of its bytes. projects.readFolderPack and projects.writeFolderPack name the pack by it. */
  digest: string
  /** Whether it holds the folder's .git. */
  history: boolean
}
/** The pack projects.packFolder made. */
export interface ProjectsPackFolderResult {
  pack: ProjectFolderPack
}
/** Read one piece of a project's last pack (projects.readFolderPack): at most x-channelRules.copyChunkBytes from offset. Refused folder_pack_gone when the digest is not the last pack's. */
export interface ProjectsReadFolderPackParams {
  /** The project that was packed. */
  projectId: string
  /** The pack's digest, as projects.packFolder answered it. */
  digest: string
  /** Where the piece starts, at most the pack's size. */
  offset: number
}
/** One piece of a pack; empty at its end. */
export interface ProjectsReadFolderPackResult {
  /** The piece's bytes, base64 with padding: at most x-channelRules.copyChunkBytes of them. */
  data: string
}
/** Find a project's icon (projects.getIcon): the picture its folder and resources most likely use as the project's own, an app icon, a web manifest or favicon, or a logo. Answered to whoever may use the project. */
export interface ProjectsGetIconParams {
  /** The project whose icon is asked for. */
  projectId: string
}
/** A project's icon, fitted to at most 128 px a side. */
export interface ProjectIcon {
  /** What the bytes are, read from the bytes themselves. */
  mediaType: "image/png" | "image/jpeg" | "image/svg+xml"
  /** The picture's bytes, base64 with padding: at most 65,536 of them. */
  data: string
}
/** The project's icon, or null when its folder and resources hold none that looks like one. */
export interface ProjectsGetIconResult {
  /** The icon found, or null. */
  icon: ProjectIcon | null
}
/** Take one piece of a pack into a twin's folder (projects.writeFolderPack), on the twin's gateway. Pieces are taken in order: one that does not start where the staged bytes end is not taken, and the answer says where they end. With the last piece, when the staged bytes have the digest named, the files land in the twin's folder, never over one it holds already; from then on every piece is answered seeded, so the copy lands once. Only a twin made in a folder of its own (twinOf, folderMade) takes one; any other project is refused invalid_request. Taken only from the project's owner. */
export interface ProjectsWriteFolderPackParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The twin. */
  projectId: string
  /** The whole pack's digest. */
  digest: string
  /** The whole pack's bytes. */
  size: number
  /** Where this piece starts in the pack. */
  offset: number
  /** The piece's bytes, base64 with padding: at most x-channelRules.copyChunkBytes of them. Empty asks only where the copy stands. */
  data: string
}
/** Where the twin's copy stands after projects.writeFolderPack. */
export interface ProjectsWriteFolderPackResult {
  /** The bytes of this pack staged so far: the next piece starts here. The pack's size once seeded. */
  received: number
  /** Whether the twin's folder holds its copy. Once it does, nothing more is taken. */
  seeded: boolean
}
/** Which page of the caller's projects to list (projects.list). Empty for the first. */
export interface ProjectsListParams {
  /** The cursor an earlier page returned: list the projects made after that one. An id the caller has no project under is refused invalid_request. */
  after?: string
}
/** One page of the caller's projects (projects.list): in the order they were made. */
export interface ProjectsListResult {
  /** This page's projects, as many as fit one frame. */
  items: Project[]
  /** False when the frame bound left some out: the later ones made, listed from cursor. */
  complete: boolean
  /** Present exactly when complete is false: the last project on this page, to send back as after for the next one. */
  next?: string
}
/** Read the owner-only registered webhook checkpoint. Performs no canonical record I/O or delivery control. */
export interface SessionsGetWebhookCursorParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The actual registered webhook target credential owned by this session owner; this is not a paired-device selector. */
  credentialId: string
  /** Explicitly request a separately observed canonical Head under current owner read authority. Omitted/false performs no canonical admission or physical Head I/O. This does not reconcile or mutate the native checkpoint. */
  includeSourceHead?: boolean
}
/** Reset only a frozen webhook checkpoint. requestId is its server-issued frozen capture UUID. Fresh owner authorization applies on replay; no caller-supplied scope or offset is accepted. */
export interface SessionsResetWebhookCursorParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** The actual registered webhook target credential owned by this session owner; this is not a paired-device selector. */
  credentialId: string
  /** The frozen capture UUID returned by the owner cursor query. Explicit retries retain this exact identity. */
  requestId: string
}
/** Current native scoped checkpoint, without reconciliation or publication. An explicitly requested observedSourceHead is read afterward under current owner authority; compare complete scopes before positions. requestId is available only while reset-required. Neither observation grants receiver or send authority. */
export interface SessionsGetWebhookCursorResult {
  /** Complete scope/incarnation bound to the native checkpoint; its presence grants no read or delivery authority. */
  scope: RecordScope
  /** Canonical unsigned decimal position committed in this native scope. */
  position: string
  /** Whether fresh source capture requires an explicit owner reset for this frozen generation. */
  resetRequired: boolean
  /** Frozen capture UUID when resetRequired is true; null otherwise. Not a caller-selected rewind identity. */
  requestId: string | null
  /** Present only when explicitly requested and successfully read. Observed after the native checkpoint; these are separate non-atomic observations. Not a delivery, reset, publication or current-at-commit acknowledgement. */
  observedSourceHead?: SessionsGetRecordsHeadResult
}
/** Immutable result: reset applied for this explicitly observed scope at position zero. Does not promise current-at-commit, resumed delivery or current resetRequired status. Same request replays this result without another rewind. */
export interface SessionsResetWebhookCursorResult {
  /** Original frozen capture request UUID; matching replay returns the same selection without another rewind. */
  requestId: string
  /** Immutable native selection and audit receipt UUID for this applied reset. */
  receiptId: string
  /** Complete server-observed incarnation selected by this reset. It need not remain current when the native commit completes. */
  scope: RecordScope
  /** Scoped checkpoint selected by the reset, always zero in the returned observed incarnation. */
  position: "0"
  /** Original native selection observation time in Unix milliseconds, retained unchanged on replay. */
  appliedAtMs: number
}
/** Result of voice.getStatus, voice.setKey and voice.deleteKey: whether the gateway holds a realtime voice key. The key itself is never returned. */
export interface VoiceStatus {
  /** Whether a key is saved in the gateway's vault. */
  keySaved: boolean
  /** The realtime model a call runs. */
  model: string
}
/** Save the realtime voice provider's API key in the gateway's vault, replacing any saved one (voice.setKey). */
export interface VoiceSetKeyParams {
  /** The key: printable ASCII with no spaces. */
  key: string
}
/** A section-wide voice session: decisions covers every waiting, already-shown ask asked of the caller. */
export const VoiceCallPlace = { Decisions: "decisions" } as const
export type VoiceCallPlace = (typeof VoiceCallPlace)[keyof typeof VoiceCallPlace]
/** Start a voice call about one session or over the Decisions queue (voice.startCall): pass either sessionId for a chat call or place: "decisions" for a Decisions session. */
export interface VoiceStartCallParams {
  /** A chat call: the session the call talks to. Mutually exclusive with place. */
  sessionId?: string
  /** A Decisions session call: one call grant over the person's waiting, shown asks, with a 30-second call lease pausing auto-pick. Mutually exclusive with sessionId. */
  place?: VoiceCallPlace
  /** The caller carries out end_call, open_browser_tab and open_place itself, so a chat call may be offered them. Left out or false: the call is only told send_to_agent and stop_agent. */
  windowTools?: boolean
}
/** Renew or end a Decisions voice session grant and its auto-pick lease (voice.renewCall, voice.endCall). */
export interface VoiceCallLeaseParams {
  /** The Decisions call grant returned by voice.startCall. */
  grantId: string
}
/** Result of voice.renewCall: the new Unix millisecond deadline of the call's auto-pick lease. */
export interface VoiceRenewCallResult {
  /** Unix milliseconds when the lease expires if not renewed. */
  expiresAtMs: number
}
/** How the window connects a call. webrtc: OpenAI's realtime calls over WebRTC, with the microphone and spoken audio. scripted: a WebSocket carrying the same realtime events and no audio, served by a scripted provider the gateway was started with (the stress check's fake). */
export const VoiceTransport = { Webrtc: "webrtc", Scripted: "scripted" } as const
export type VoiceTransport = (typeof VoiceTransport)[keyof typeof VoiceTransport]
/** The functions a voice call may call. A chat call: send_to_agent sends what the person asked, in their own transcribed words, to the session as a message; stop_agent stops the agent's running turn, as the Stop button does. A chat call started with windowTools, carried out by the window that started it: end_call hangs the call up; open_browser_tab opens a web page or a search in a new browser tab; open_place shows a VoicePlace. A Decisions session call: end_call too; every tool names its askId; the six reads are answered by voice.callTool; open_decision, pick_choice, decide, undo, later, and rethink act through the window's Decisions viewer. */
export const VoiceToolName = {
  SendToAgent: "send_to_agent",
  StopAgent: "stop_agent",
  ReadSession: "read_session",
  ListChanges: "list_changes",
  ReadChange: "read_change",
  ListFiles: "list_files",
  ReadFile: "read_file",
  SearchFiles: "search_files",
  OpenDecision: "open_decision",
  PickChoice: "pick_choice",
  Decide: "decide",
  Undo: "undo",
  Later: "later",
  Rethink: "rethink",
  EndCall: "end_call",
  OpenBrowserTab: "open_browser_tab",
  OpenPlace: "open_place",
} as const
export type VoiceToolName = (typeof VoiceToolName)[keyof typeof VoiceToolName]
/** A page of the app a voice call can show with open_place. settings can be opened at one setting, named by its about words. */
export const VoicePlace = {
  Tasks: "tasks",
  Projects: "projects",
  Library: "library",
  Devices: "devices",
  Settings: "settings",
} as const
export type VoicePlace = (typeof VoicePlace)[keyof typeof VoicePlace]
/** What a decision call reads. read_session: earlier turns of the session, newest first, a page at a time. list_changes: the files the session changed. read_change: one changed file's diff. list_files: a folder inside the session's folder. read_file: a text file inside the session's folder. search_files: lines that contain a word, inside the session's folder. */
export const VoiceReadTool = {
  ReadSession: "read_session",
  ListChanges: "list_changes",
  ReadChange: "read_change",
  ListFiles: "list_files",
  ReadFile: "read_file",
  SearchFiles: "search_files",
} as const
export type VoiceReadTool = (typeof VoiceReadTool)[keyof typeof VoiceReadTool]
/** What to read, as the voice asked. Each tool reads only the fields it names. */
export interface VoiceReadArguments {
  /** list_files, read_file, read_change: a path relative to the session's folder. Empty or absent is the folder itself. */
  path?: string
  /** read_file and read_change: the byte to start from. read_session: how many turns to skip from the newest. */
  offset?: number
  /** search_files: the words to look for, matched without regard to case. */
  query?: string
}
/** One read a Decisions voice session asked for (voice.callTool). Answered only for a live Decisions grant minted for this caller while the named ask still waits and is shown. */
export interface VoiceCallToolParams {
  /** The grant voice.startCall returned for the call. */
  grantId: string
  /** The waiting ask whose asking chat and folder to read. */
  askId: string
  /** Which read. */
  tool: VoiceReadTool
  /** What to read. */
  arguments: VoiceReadArguments
}
/** Result of voice.callTool: plain text for the voice to read, at most 16 KiB, and where the next page starts when more follows. */
export interface VoiceCallToolResult {
  /** What was read, as plain text. A refused path or a file that cannot be read says so here in one line. */
  text: string
  /** read_session, read_file and read_change: present when more follows, the offset to read on from. Absent when this is the end. */
  next?: number
}
/** Result of voice.startCall: how to connect one call. The secret is good for one connection before expiresAtMs; what the call is told and may call was fixed when it was minted. */
export interface VoiceCall {
  /** How to connect. */
  transport: VoiceTransport
  /** Where to connect: the WebRTC offer's address, or the scripted provider's WebSocket. */
  callUrl: string
  /** The short-lived secret the connection presents. Never the saved key. */
  clientSecret: string
  /** Unix milliseconds after which the secret connects nothing. */
  expiresAtMs: number
  /** The realtime model the call runs. */
  model: string
  /** A Decisions session call's grant, named by each voice.callTool, voice.renewCall, voice.endCall, and voice-settled send. Absent for a chat call. */
  grantId?: string
  /** Unix milliseconds when the Decisions session's auto-pick lease expires unless renewed. Absent for a chat call. */
  leaseExpiresAtMs?: number
}
/** Why the gateway refused a voice method. not_supported: this gateway has no voice provider. voice_key_missing: no key is saved. voice_key_rejected: the provider refused the saved key. voice_unreachable: the provider could not be reached or answered something unreadable. unavailable: the vault could not save or delete the key; what was saved still is. audit_unavailable: the change could not be recorded, so nothing changed and no call started. vault_locked: unlock Nessa first. decision_not_waiting: the ask a decision call is about is not waiting in that session, or is not this caller's. voice_grant_unknown: no live grant by that id for this caller: the grant expired or was let go, or it was never this caller's. A grant whose ask stopped waiting answers decision_not_waiting. */
export const VoiceErrorCode = {
  NotSupported: "not_supported",
  VoiceKeyMissing: "voice_key_missing",
  VoiceKeyRejected: "voice_key_rejected",
  VoiceUnreachable: "voice_unreachable",
  Unavailable: "unavailable",
  AuditUnavailable: "audit_unavailable",
  VaultLocked: "vault_locked",
  DecisionNotWaiting: "decision_not_waiting",
  VoiceGrantUnknown: "voice_grant_unknown",
} as const
export type VoiceErrorCode = (typeof VoiceErrorCode)[keyof typeof VoiceErrorCode]
/** Which agents a style is for: a project's coordinator, or every other session (a thread). */
export const ReplyStyleRole = { Coordinator: "coordinator", Session: "session" } as const
export type ReplyStyleRole = (typeof ReplyStyleRole)[keyof typeof ReplyStyleRole]
/** plain: Nessa's own plain style for the role. off: no style instructions; the agent talks as its harness does. custom: the person's own text. */
export const ReplyStyleMode = { Plain: "plain", Off: "off", Custom: "custom" } as const
export type ReplyStyleMode = (typeof ReplyStyleMode)[keyof typeof ReplyStyleMode]
/** One reply style. */
export interface ReplyStyleChoice {
  /** Which style. */
  mode: ReplyStyleMode
  /** The person's own style, as the agent is told it. Present only in custom mode. */
  text?: string
}
/** One level's own choices, one per role. A role left out follows the level above. */
export interface ReplyStyleRoles {
  /** The coordinator's own choice; omitted inherits. */
  coordinator?: ReplyStyleChoice
  /** Threads' own choice; omitted inherits. */
  session?: ReplyStyleChoice
}
/** Read how agents talk: the caller's Nessa-level choices and, for a project, its own. */
export interface ReplyStylesGetParams {
  /** Stored project identity; omitted, or default, reads the Nessa level. */
  projectId?: string
}
/** default: remove this level's choice, so it follows the level above (Nessa's plain style above the Nessa level). plain, off, custom: keep that choice. */
export const ReplyStyleSelection = {
  Default: "default",
  Plain: "plain",
  Off: "off",
  Custom: "custom",
} as const
export type ReplyStyleSelection =
  (typeof ReplyStyleSelection)[keyof typeof ReplyStyleSelection]
/** Save how one role's agents talk, at the Nessa level or for one project. Reaches sessions created after it: a session keeps the style it started with, because changing its prompt would start a fresh session that has forgotten it. Recorded in the settings audit. */
export interface ReplyStylesSetParams {
  /** Stored project identity; omitted saves the Nessa level. */
  projectId?: string
  /** Whose style changes. */
  role: ReplyStyleRole
  /** The choice; custom requires text. */
  mode: ReplyStyleSelection
  /** The person's own style. Leading and trailing space is removed and nothing may be left. Present only in custom mode. */
  text?: string
}
/** How agents talk, as one read: each level's own choices and what each role gets. */
export interface ReplyStyles {
  /** The stored project read or saved; omitted for the Nessa level. */
  projectId?: string
  /** The caller's Nessa-level choices. */
  nessa: ReplyStyleRoles
  /** The project's own choices; omitted for the Nessa level. */
  project?: ReplyStyleRoles
  /** The style each role's new sessions start with here. */
  effective: ReplyStyleEffective
}
/** The style each role's new sessions start with. */
export interface ReplyStyleEffective {
  /** What a new coordinator here is told. */
  coordinator: ReplyStyleChoice
  /** What a new thread here is told. */
  session: ReplyStyleChoice
}
/** One step of a piece of work. planning: works out the steps first. plan_review: looks for gaps in the plan. work: does the task. work_review: checks the result before it's done. docs: writes down what was done. */
export const WorkStep = {
  Planning: "planning",
  PlanReview: "plan_review",
  Work: "work",
  WorkReview: "work_review",
  Docs: "docs",
} as const
export type WorkStep = (typeof WorkStep)[keyof typeof WorkStep]
/** An agent, one of its models and a thinking level. */
export interface StepPick {
  /** The agent that does it. */
  agent: string
  /** The model it runs on. */
  model: string
  /** The thinking level it works at, one the model lists; omitted leaves the agent's own. */
  effort?: string
}
/** Read who does each step of a made project's work. A project the caller may not change, and the default project, are refused project_not_found. */
export interface StepAgentsGetParams {
  /** The made project. */
  projectId: string
}
/** Choose who does steps of a made project's work, or go back to what is suggested. An agent, model or level that can't start here is refused invalid_request and nothing changes. The project's main agent is told with its next turn. Recorded in the settings audit. */
export interface StepAgentsSetParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** The made project. */
  projectId: string
  /** The steps that change, all of them or none. */
  steps: WorkStep[]
  /** Who does them; omitted takes their picks back, so each is suggested again. */
  pick?: StepPick
}
/** One step and who does it. */
export interface StepAgent {
  /** Which step. */
  step: WorkStep
  /** Who Nessa suggests, from the agents that can start here; omitted when none can. */
  suggested?: StepPick
  /** Who a person picked; omitted when nobody did. */
  picked?: StepPick
  /** Who does it: the pick while it can start, else the suggestion. The project's main agent is told this. */
  used?: StepPick
}
/** Who does each step of a project's work. */
export interface StepAgents {
  /** The made project. */
  projectId: string
  /** Every step, in the order the work goes. */
  steps: StepAgent[]
}
/** The turn ended because a cost limit had no room for its next model request; the egress refused it (403 nessa_budget_exhausted) and the leader read the refusal row. Never auto-continued. Amounts are shown only to admins (budgets.list). An admin raising the limit lets the turn be resumed; otherwise it can resume after periodEndMs. */
export interface SessionBudgetExhausted {
  scope: "organization" | "team" | "person"
  period: BudgetPeriod
  periodEndMs: number
}
/** Destroy every generation of the session's org sandbox and its snapshot; the next turn starts from a fresh clone. Refused turn_running while a run or background task is live, and sandbox_reset_denied when Cedar sandbox.reset denies the caller. */
export interface SessionsResetSandboxParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Identity of this deliberate control action; an uncertain acknowledgement requires a fresh read, not replay. */
  requestId: string
  /** The revision of the session's latest lease the caller read (its view's lease.revision; 0 when it showed none). Every turn takes a new lease, so the reset is made only while no turn has run since that read (session_setup_changed otherwise). A view's own revision is not used: it is new on every read of a session with no live agent. */
  ifLease?: number
}
/** The reset was recorded. The sandbox is asleep with no snapshot; the old generations are stopped and deleted after the record is written. */
export interface SessionsResetSandboxResult {
  /** The requestId of the reset. */
  requestId: string
  sandbox: SessionSandbox
}
/** The org sandbox this session's turns run in, projected from the leader's sandbox record; never set by a client. Present only for a session that runs in an org sandbox. waking: a message is held until the sandbox answers, within wakeBudgetMs. sleeping: a snapshot is committed and the instance is being stopped; the next message wakes a new generation from it. unavailable: the last wake failed; the next message tries again. */
export interface SessionSandbox {
  /** The record's state. */
  state: "asleep" | "waking" | "awake" | "sleeping" | "unavailable"
  /** The record's generation; every wake starts a new one. 0 before the first wake. Compare for equality only. */
  generation: number
  /** When the record entered this state, in Unix milliseconds on the gateway's clock; measure against the view's serverNowMs. */
  sinceMs: number
  /** Present exactly while state is waking: how long after sinceMs the controller waits for the runner before it gives the wake up. */
  wakeBudgetMs?: number
}
/** Bind a team-owned session to a profile its owning group may use (owned by that group or by the organization). Applies from the next turn; a running turn keeps the agent, model and payer it started with. A session owned by a person cannot be bound: personal chats keep their own agent and subscription. A retry returns the original applied result. Reusing a request ID for a different session, profile or binding condition is an idempotency conflict. */
export interface SessionsSetProfileParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** A profile id. */
  profileId: string
  /** For an implicit composer default, bind only if the session is still unbound. An existing binding is kept and the result is applied: false. Omit or pass false for an explicit choice. */
  ifUnbound?: boolean
}
/** Who a turn ran for and who paid, fixed in the turn record when the turn started; a successor turn after a leader change carries its predecessor's facts unchanged. Present on the turn's messages in a group-owned session. */
export interface SessionTurnFacts {
  /** The person the turn is attributed to. */
  initiatorId: string
  /** The group that owned the session when the turn started. */
  owningGroupId: string
  /** Whose key pays this turn. */
  payerKind: "team" | "organization"
  /** The paying group's id; the root group for the organization. */
  payerId: string
  /** True when the owning team had no key and the organization pays. */
  payerFallback: boolean
  /** The profile the turn ran on. */
  profileId: string
  /** The profile set's revision read at turn start. */
  profileRevision: number
}
/** The committed selection required before admitting new work. */
export interface SessionExpectedSelection {
  /** The agent expected to run this session. A different agent is refused with selection_changed. */
  agent: string
  /** Exact model identifier within the session provider. */
  model: string
}
/** A switch receipt includes the committed approval mode exactly when applied. */
export interface SessionsSetAgentResult {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** Whether the requested change was applied or already acknowledged. */
  applied: boolean
  /** Approval preset committed by this switch. */
  approvalMode?: ApprovalMode
}
/** Token counts, context occupancy, and reported cost for a turn or session. */
export interface SessionPromptUsage {
  /** Input tokens reported for this turn or session. */
  inputTokens?: number
  /** Output tokens reported for this turn or session. */
  outputTokens?: number
  /** Reasoning tokens reported separately by the provider. */
  reasoningTokens?: number
  /** Cached input tokens read during this turn or session. */
  cacheReadTokens?: number
  /** Live context window tokens occupied after the turn. */
  contextUsedTokens?: number
  /** Context window limit in tokens reported by the provider. */
  contextSizeTokens?: number
  /** Provider-reported cost amount string. */
  costAmount?: string
  /** ISO currency code for costAmount. */
  costCurrency?: string
}
/** Where the session stands right now. */
export const ScorecardStandingState = {
  Working: "working",
  Stopped: "stopped",
  Ready: "ready",
  NeedsOk: "needs_ok",
  NeedsAnswer: "needs_answer",
  Stuck: "stuck",
} as const
export type ScorecardStandingState =
  (typeof ScorecardStandingState)[keyof typeof ScorecardStandingState]
/** Current session standing for the scorecard overview. */
export interface ScorecardStanding {
  state: ScorecardStandingState
  /** For ready: whether the branch has been pushed. Absent when unknown. */
  isPushed?: boolean
  /** For ready: newest command whose last finished run failed. */
  stillFailing?: string
  /** For needs_ok: tool or command waiting on approval. */
  tool?: string
  /** For needs_answer: open question waiting on an answer. */
  question?: string
  /** For stuck: consecutive failure count on the newest streak. */
  failedTimes?: number
}
/** How the session's newest test command stands. */
export const ScorecardTestsState = {
  Passed: "passed",
  Failing: "failing",
  NotRun: "not_run",
} as const
export type ScorecardTestsState =
  (typeof ScorecardTestsState)[keyof typeof ScorecardTestsState]
/** Status of the session's test runs. */
export interface ScorecardTestsStand {
  state: ScorecardTestsState
  /** Test command that ran, present for passed and failing. */
  command?: string
}
/** Diff line totals for the session. */
export interface ScorecardChanges {
  /** Lines added. */
  additions: number
  /** Lines deleted. */
  deletions: number
}
/** Summary of reported rule adherence on this session. */
export interface ScorecardRulesSummary {
  /** Count of rules corrected during this session. */
  corrected: number
}
/** Longest single human wait interval on the session. */
export interface ScorecardLongestWait {
  /** Duration in milliseconds. */
  ms: number
  /** Tool, command, or question that waited on the person. */
  on: string
}
/** Session duration and human-wait breakdown. */
export interface ScorecardTimeSpent {
  /** Total elapsed turn and human-wait time in milliseconds. */
  totalMs: number
  /** Time spent waiting on the person in milliseconds, excluding helper screening. */
  waitedOnYouMs: number
  /** Longest single human wait when any occurred. */
  longestWait?: ScorecardLongestWait
}
/** Read the scorecard overview for one session. */
export interface ScorecardGetOverviewParams {
  /** Canonical lowercase hyphenated UUID identifying the session. */
  sessionId: string
}
/** Scorecard overview metrics for one session. Absent fields are unknown, never faked as zero. */
export interface ScorecardOverview {
  standing: ScorecardStanding
  tests?: ScorecardTestsStand
  changes?: ScorecardChanges
  rules?: ScorecardRulesSummary
  /** Count of steers recorded on this session. */
  steers?: number
  /** Total tool calls on this session, including waiting and running. */
  toolCalls?: number
  /** Session cost in USD microdollars when known. */
  costMicros?: number
  time?: ScorecardTimeSpent
}
/** Turn and optional tool call location inside a session. */
export interface ScorecardSpot {
  /** Turn identifier in the session. */
  turnId: string
  /** Optional tool call identifier inside the turn. */
  toolCallId?: string
}
/** Grouped tool call category. */
export const ScorecardToolGroupKind = {
  Command: "command",
  Edit: "edit",
  Read: "read",
  Search: "search",
  Other: "other",
} as const
export type ScorecardToolGroupKind =
  (typeof ScorecardToolGroupKind)[keyof typeof ScorecardToolGroupKind]
/** Known cause of a failed tool call. */
export const ScorecardToolFailure = {
  ExitCode: "exit_code",
  TimedOut: "timed_out",
  RefusedByRule: "refused_by_rule",
  Connection: "connection",
  AgentError: "agent_error",
} as const
export type ScorecardToolFailure =
  (typeof ScorecardToolFailure)[keyof typeof ScorecardToolFailure]
/** Lifecycle or terminal state of one tool run. */
export const ScorecardToolRunState = {
  Waiting: "waiting",
  Running: "running",
  Completed: "completed",
  Failed: "failed",
  NotRun: "not_run",
} as const
export type ScorecardToolRunState =
  (typeof ScorecardToolRunState)[keyof typeof ScorecardToolRunState]
/** Why a tool call did not run. */
export const ScorecardToolNotRunBy = { You: "you", Stop: "stop" } as const
export type ScorecardToolNotRunBy =
  (typeof ScorecardToolNotRunBy)[keyof typeof ScorecardToolNotRunBy]
/** How one tool call stands or ended. */
export interface ScorecardToolRunEnd {
  state: ScorecardToolRunState
  /** Active post-approval duration in milliseconds for completed runs. */
  ms?: number
  /** Failure reason when known for failed runs. */
  why?: ScorecardToolFailure
  /** Who prevented execution for not_run calls. */
  by?: ScorecardToolNotRunBy
}
/** One tool call run inside a tool group. */
export interface ScorecardToolRun {
  /** Unique tool run identifier within the session. */
  id: string
  /** One-based turn number. */
  turn: number
  /** Snippet of the turn prompt. */
  turnText: string
  spot: ScorecardSpot
  end: ScorecardToolRunEnd
}
/** Tool calls grouped by kind and target. */
export interface ScorecardToolGroup {
  /** Group key of kind and target. */
  key: string
  kind: ScorecardToolGroupKind
  /** Command, file path, or search words. */
  target: string
  /** Total calls in this group. */
  runs: number
  /** Failed run count, excluding refused or stopped not_run calls. */
  failures: number
  /** True when the last finished run in this group failed. */
  isFailing: boolean
  latest: ScorecardToolRun
}
/** Section identifier on the tools view. */
export const ScorecardToolSectionId = {
  Failing: "failing",
  Failed: "failed",
  Command: "command",
  Edit: "edit",
  Look: "look",
  Other: "other",
} as const
export type ScorecardToolSectionId =
  (typeof ScorecardToolSectionId)[keyof typeof ScorecardToolSectionId]
/** One bounded page of tool groups within a section. */
export interface ScorecardToolGroupPart {
  items: ScorecardToolGroup[]
  /** Opaque continuation key when more groups remain. */
  next?: string
  /** Remaining group count after items. */
  left?: number
}
/** One tool section with its count and initial page of groups. */
export interface ScorecardToolSection {
  id: ScorecardToolSectionId
  /** Group count in failing and failed, total run count in other sections. */
  count: number
  groups: ScorecardToolGroupPart
}
/** Filter tab on the tools view. */
export const ScorecardToolShow = {
  Everything: "everything",
  Look: "look",
  Edit: "edit",
  Command: "command",
  Failed: "failed",
} as const
export type ScorecardToolShow = (typeof ScorecardToolShow)[keyof typeof ScorecardToolShow]
/** Search and filter criteria for scorecard tool groups. */
export interface ScorecardToolAsk {
  /** Case-insensitive substring matched against target. */
  find: string
  show: ScorecardToolShow
}
/** List tool sections for a session scorecard. */
export interface ScorecardListToolsParams {
  sessionId: string
  ask: ScorecardToolAsk
  /** Maximum groups returned per section. */
  limit: number
}
/** Tool sections matching the filter. */
export interface ScorecardListToolsResult {
  items: ScorecardToolSection[]
}
/** Read the next page of tool groups in one section. */
export interface ScorecardListMoreToolsParams {
  sessionId: string
  ask: ScorecardToolAsk
  section: ScorecardToolSectionId
  /** Last group key from the previous page. */
  after: string
  limit: number
}
/** Next page of tool groups in one section. */
export interface ScorecardListMoreToolsResult {
  items: ScorecardToolGroup[]
  next?: string
  left?: number
}
/** List newest-first runs of one tool group. */
export interface ScorecardListRunsParams {
  sessionId: string
  groupKey: string
  limit: number
}
/** First page of runs for one tool group, newest first. */
export interface ScorecardListRunsResult {
  items: ScorecardToolRun[]
  next?: string
  left?: number
}
/** Read the next page of runs for one tool group. */
export interface ScorecardListMoreRunsParams {
  sessionId: string
  groupKey: string
  after: string
  limit: number
}
/** Next page of runs for one tool group. */
export interface ScorecardListMoreRunsResult {
  items: ScorecardToolRun[]
  next?: string
  left?: number
}
/** Adherence state of a project rule on this session. */
export const ScorecardRuleState = {
  Corrected: "corrected",
  Followed: "followed",
  NotUsed: "not_used",
  Told: "told",
} as const
export type ScorecardRuleState =
  (typeof ScorecardRuleState)[keyof typeof ScorecardRuleState]
/** One recorded citation or correction of a project rule. */
export interface ScorecardRuleUse {
  id: string
  turn: number
  note: string
  spot: ScorecardSpot
}
/** One rule told to the session, at its newest told revision, with recorded uses. */
export interface ScorecardRule {
  id: string
  rev: number
  text: string
  state: ScorecardRuleState
  uses: ScorecardRuleUse[]
}
/** List rules told to a session, corrected first. */
export interface ScorecardListRulesParams {
  sessionId: string
}
/** Rules told to the session, corrected first. */
export interface ScorecardListRulesResult {
  items: ScorecardRule[]
}
/** Kind of steering intervention recorded on a session. */
export const ScorecardSteerKind = {
  Steered: "steered",
  Stopped: "stopped",
  Refused: "refused",
  OtherAnswer: "other_answer",
  ChangedPlan: "changed_plan",
  Undone: "undone",
} as const
export type ScorecardSteerKind =
  (typeof ScorecardSteerKind)[keyof typeof ScorecardSteerKind]
/** Filter over steer kinds. */
export const ScorecardSteerKindFilter = {
  Any: "any",
  Steered: "steered",
  Stopped: "stopped",
  Refused: "refused",
  OtherAnswer: "other_answer",
  ChangedPlan: "changed_plan",
  Undone: "undone",
} as const
export type ScorecardSteerKindFilter =
  (typeof ScorecardSteerKindFilter)[keyof typeof ScorecardSteerKindFilter]
/** Distinguished origin actor that produced the steer. */
export const ScorecardSteerOriginKind = {
  Person: "person",
  Grant: "grant",
  Agent: "agent",
  Workflow: "workflow",
  Event: "event",
  DecisionHelper: "decision_helper",
  AutoPick: "auto_pick",
  App: "app",
  Plugin: "plugin",
  Nudge: "nudge",
  Internal: "internal",
} as const
export type ScorecardSteerOriginKind =
  (typeof ScorecardSteerOriginKind)[keyof typeof ScorecardSteerOriginKind]
/** Filter over steer origins. human matches person and grant. */
export const ScorecardSteerOriginFilter = {
  Any: "any",
  Human: "human",
  Person: "person",
  Grant: "grant",
  Agent: "agent",
  Workflow: "workflow",
  Event: "event",
  DecisionHelper: "decision_helper",
  AutoPick: "auto_pick",
  App: "app",
  Plugin: "plugin",
  Nudge: "nudge",
  Internal: "internal",
} as const
export type ScorecardSteerOriginFilter =
  (typeof ScorecardSteerOriginFilter)[keyof typeof ScorecardSteerOriginFilter]
/** Origin kind and optional provenance detail of a steer. */
export interface ScorecardSteerOrigin {
  kind: ScorecardSteerOriginKind
  detail?: string
}
/** One recorded steering intervention, newest first. */
export interface ScorecardSteer {
  id: string
  kind: ScorecardSteerKind
  origin: ScorecardSteerOrigin
  words?: string
  /** Unix milliseconds when the steer happened. */
  atMs: number
  /** Unix milliseconds when the steer was sent into a follow-up session. */
  sentAtMs?: number
  sessionTitle: string
  before: string
  target?: string
  after?: string
}
/** Scope of steers listed or sent. */
export const ScorecardSteerPlace = {
  Session: "session",
  Project: "project",
  Everywhere: "everywhere",
} as const
export type ScorecardSteerPlace =
  (typeof ScorecardSteerPlace)[keyof typeof ScorecardSteerPlace]
/** Filter criteria for listing steers. */
export interface ScorecardSteerAsk {
  place: ScorecardSteerPlace
  kind: ScorecardSteerKindFilter
  /** Lookback window in days for project and everywhere scopes; omitted for a single session or all time. */
  days?: number
  isUnsentOnly: boolean
  /** Optional origin filter; omitted or any includes all origins, human includes person and grant. */
  origin?: ScorecardSteerOriginFilter
}
/** List the first page of steers matching ask. */
export interface ScorecardListSteersParams {
  sessionId: string
  ask: ScorecardSteerAsk
  limit: number
}
/** First page of steers, newest first. */
export interface ScorecardListSteersResult {
  items: ScorecardSteer[]
  next?: string
  left?: number
}
/** Read the next page of steers after a steer identifier. */
export interface ScorecardListMoreSteersParams {
  sessionId: string
  ask: ScorecardSteerAsk
  after: string
  limit: number
}
/** Next page of steers, newest first. */
export interface ScorecardListMoreSteersResult {
  items: ScorecardSteer[]
  next?: string
  left?: number
}
/** Idempotently start a new session with selected steers and mark them sent once started. */
export interface ScorecardSendSteersParams {
  sessionId: string
  requestId: string
  steerIds: string[]
  prompt: string
  agentId: string
  place: ScorecardSteerPlace
}
/** Session started from the selected steers. */
export interface ScorecardSendSteersResult {
  sessionId: string
}
/** Mark batch-processed steers as evaluated without starting a session. */
export interface ProjectsMarkSteersEvaluatedParams {
  projectId?: string
  requestId: string
  steerIds: string[]
}
/** Count of steers marked evaluated. */
export interface ProjectsMarkSteersEvaluatedResult {
  marked: number
}
export const transcriptStates = [
  "not_loaded",
  "partial",
  "complete_empty",
  "complete",
  "stale",
  "unknown",
] as const
/** A channel's bounds, as x-channelRules publishes them: at most maxChannels per person; a name of 1 to maxNameChars characters once trimmed; notes of at most maxNotesBytes bytes; at most maxResources files and folders of at most maxResourceBytes bytes of paths in all; each path at most maxPathBytes bytes. The gateway refuses past them (invalid_request, project_limit_reached); a client may refuse early by reading these. */
export const channelRules = {
  maxChannels: 1000,
  maxNameChars: 80,
  maxNotesBytes: 8192,
  maxResources: 32,
  maxResourceBytes: 16384,
  maxPathBytes: 4096,
  maxTwins: 32,
  maxTwinGatewayBytes: 200,
  maxCopyBytes: 67108864,
  copyChunkBytes: 32768,
} as const
/** Kind/metadata relationships derived from SessionEvent's JSON Schema conditionals. */
export const conversationEventMetadataRules = [
  {
    kind: "turn.accepted",
    required: ["turnId", "status"],
    forbidden: ["toolId", "name", "outcome"],
    values: {
      status: ["accepted"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "turn.started",
    required: ["turnId", "status"],
    forbidden: ["toolId", "name", "outcome"],
    values: {
      status: ["running"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "turn.ended",
    required: ["turnId", "status", "outcome"],
    forbidden: ["toolId", "name"],
    values: {
      status: ["settled"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "tool.updated",
    required: ["turnId", "toolId"],
    forbidden: ["outcome"],
    values: {
      status: ["pending", "running", "completed", "failed"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "state.changed",
    required: ["status"],
    forbidden: ["turnId", "toolId", "name", "outcome"],
    values: {
      status: ["opened"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "state.changed",
    required: ["turnId", "status", "outcome"],
    forbidden: ["toolId", "name"],
    values: {
      status: ["settlement_updated"],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
  {
    kind: "state.changed",
    required: ["turnId", "status"],
    forbidden: ["toolId", "name", "outcome"],
    values: {
      status: [
        "queued",
        "injected",
        "settled",
        "cancelled",
        "not_resumed",
        "waiting_permission",
        "permission_cancelled",
        "permission_declined",
        "permission_deadline_answered",
        "waiting_question",
        "question_closed",
        "stop_requested",
      ],
      outcome: [
        "completed",
        "output_limit",
        "request_limit",
        "refused",
        "cancelled",
        "failed",
      ],
    },
  },
] as const
