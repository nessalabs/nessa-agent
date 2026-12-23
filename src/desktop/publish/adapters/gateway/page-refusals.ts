import {
  CallFailed,
  cloudLimitOf,
  failedRun,
  PageErrorCode,
  publishingPausedForEveryone,
  Refusal,
  refusalAmong,
  refusalCode,
  type NessaCloudUsage,
  type NessaCloudUsageAmount,
} from "@nessa/client/internal"
import {
  CloudRefused,
  inRun,
  type CloudLimit,
  type CloudRefusal,
  type LimitReached,
} from "../../../cloud/model/refusal"
import { aHigherPlanHelps } from "../../../cloud/model/usage"
import { LibraryRefused } from "../../../workspace/model/artifact-library"

type Plain = Exclude<
  CloudRefusal["kind"],
  "limit_reached" | "wrong_code" | "recovery_code_missing" | "recovery_code_needed"
>

const refusals: Readonly<Record<PageErrorCode, Plain | { readonly limit: CloudLimit }>> =
  {
    [PageErrorCode.NotAvailableYet]: "not_available",
    [PageErrorCode.InvalidRequest]: "not_allowed",
    [PageErrorCode.VaultLocked]: "locked",
    [PageErrorCode.NessaCloudNotConfigured]: "not_available",
    [PageErrorCode.NessaCloudNotConnected]: "signed_out",
    [PageErrorCode.NessaCloudUpstreamUnavailable]: "unavailable",
    [PageErrorCode.AccountKeyMissing]: "account_key_missing",
    [PageErrorCode.UsernameNeeded]: "username_needed",
    [PageErrorCode.ArtifactNotFound]: "gone",
    [PageErrorCode.FolderNotFound]: "place_gone",
    [PageErrorCode.ProjectNotFound]: "place_gone",
    [PageErrorCode.LibraryLimitReached]: { limit: "library" },
    [PageErrorCode.VersionCap]: { limit: "saved_versions" },
    [PageErrorCode.UnpublishedVersions]: "unpublished_versions",
    [PageErrorCode.PageNotFound]: "gone",
    [PageErrorCode.ReleaseNotFound]: "gone",
    [PageErrorCode.SaveNotFound]: "gone",
    [PageErrorCode.PersonNotFound]: "gone",
    [PageErrorCode.DraftNotFound]: "gone",
    [PageErrorCode.StaleChange]: "changed_since",
    [PageErrorCode.AccessChanged]: "access_changed",
    [PageErrorCode.SharedContentStays]: "shared_content_stays",
    [PageErrorCode.AddressTaken]: "address_taken",
    [PageErrorCode.NotPublishable]: "not_publishable",
    [PageErrorCode.CopiesOff]: "copies_off",
    [PageErrorCode.PageTooLarge]: { limit: "page_size" },
    [PageErrorCode.PageLimitReached]: { limit: "account" },
    [PageErrorCode.PublishingPaused]: "paused",
    [PageErrorCode.PageStopped]: "page_stopped",
    [PageErrorCode.NotLive]: "not_allowed",
    [PageErrorCode.NotAllowed]: "not_allowed",
    [PageErrorCode.AlreadyPublished]: "changed_since",
    [PageErrorCode.AlreadyInvited]: "already_invited",
    [PageErrorCode.NotConfirmed]: "not_allowed",
    [PageErrorCode.PublishUnconfirmed]: "unanswered",
    [PageErrorCode.RequestConflict]: "not_allowed",
    [PageErrorCode.PageStorageUnavailable]: "unavailable",
    [PageErrorCode.PageAuditUnavailable]: "unavailable",
  }

const beforePages: ReadonlyMap<string | undefined, Plain> = new Map([
  ["forbidden", "not_allowed"],
  ["unknown_method", "not_available"],
  ["temporarily_unavailable", "unavailable"],
])

const unanswered: CloudRefusal = { kind: "unanswered" }

const failures: ReadonlyMap<CallFailed["reason"], CloudRefusal> = new Map([
  ["not_connected", { kind: "offline" }],
  ["unreadable", { kind: "malformed" }],
])

export function refusalFrom(cause: unknown): CloudRefusal {
  if (cause instanceof CloudRefused) return cause.refusal
  if (cause instanceof LibraryRefused) return libraryRefusal(cause.cause)
  return inRun(saidBy(cause), failedRun(cause))
}

function libraryRefusal(cause: unknown): CloudRefusal {
  const isAnswered = cause instanceof Refusal || cause instanceof CallFailed
  return isAnswered ? refusalFrom(cause) : { kind: "offline" }
}

function plainly(kind: Plain): CloudRefusal {
  return { kind } as CloudRefusal
}

const pageRefusal = refusalAmong(PageErrorCode)

function isRepeatInDoubt(cause: unknown): boolean {
  return cause instanceof Refusal && cause.repeated && cause.applied === "unknown"
}

function saidBy(cause: unknown): CloudRefusal {
  if (cause instanceof CallFailed) return failures.get(cause.reason) ?? unanswered
  if (isRepeatInDoubt(cause)) return unanswered
  const refused = pageRefusal(cause)
  if (refused === undefined)
    return plainly(beforePages.get(refusalCode(cause)) ?? "unanswered")
  const reached = cloudLimitOf(cause)
  if (reached) {
    const { allowed: most, limit, tierHelps, whileNew, resetsAt } = reached
    return {
      kind: "limit_reached",
      limit,
      most,
      ...(tierHelps === undefined ? {} : { tierHelps }),
      ...(whileNew === undefined ? {} : { whileNew }),
      ...(resetsAt === undefined ? {} : { resetsAt }),
    }
  }
  const forEveryone = publishingPausedForEveryone(cause)
  if (forEveryone !== undefined) return { kind: "paused", forEveryone }
  const said = refusals[refused]
  return typeof said === "string"
    ? plainly(said)
    : { kind: "limit_reached", limit: said.limit }
}

export function isRefusedAs(cause: unknown, code: PageErrorCode): boolean {
  return !isRepeatInDoubt(cause) && pageRefusal(cause) === code
}

function isFull({ used, limit }: NessaCloudUsageAmount): boolean {
  return limit !== undefined && used >= limit
}

const dayMs = 24 * 60 * 60_000

export function firstPublishLimit({
  pages,
  publishesToday,
  tier,
  readAt,
}: NessaCloudUsage): LimitReached | undefined {
  if (isFull(pages))
    return {
      ...reached("pages", pages),
      tierHelps: aHigherPlanHelps(tier),
    }
  return isFull(publishesToday)
    ? {
        ...reached("publishes_per_day", publishesToday),
        resetsAt: (Math.floor(readAt / dayMs) + 1) * dayMs,
      }
    : undefined
}

function reached(
  limit: CloudLimit,
  { limit: most }: NessaCloudUsageAmount,
): LimitReached {
  return { kind: "limit_reached", limit, ...(most === undefined ? {} : { most }) }
}
