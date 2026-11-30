import type { RpcRequester } from "../application/session-port.js"
import {
  ChangedStatus,
  ProductMethod,
  type ChangedFile,
  type ChangeGuide,
  type ChangesFileParams,
  type ChangesFileResult,
  type ChangesGuideReadResult,
  type ChangesGuideSetParams,
  type ChangesGuideSetResult,
  type ChangesReadParams,
  type ChangesReadResult,
} from "../generated/product.js"

/**
 * What changed in the git repository that holds a conversation's folder, read
 * without writing into it, and the guide kept for it (owner only). Refusals
 * reject with `NessaRpcError` carrying a `ChangesErrorCode`.
 */
export type ChangesApi = {
  /** A fresh listing's first page, or with `page` a page of a kept listing. */
  read(params: ChangesReadParams): Promise<ChangesReadResult>
  /** One range of one side of a row of a kept listing, as base64. */
  file(params: ChangesFileParams): Promise<ChangesFileResult>
  /** The repository's root and the guide kept for it, if any. */
  guideRead(params: { conversationId: string }): Promise<ChangesGuideReadResult>
  /** Check a guide against a fresh listing and keep it for the root. */
  guideSet(params: ChangesGuideSetParams): Promise<ChangesGuideSetResult>
}

export function createChangesApi(session: RpcRequester): ChangesApi {
  return {
    read: async (params) =>
      changesReadResult(await session.request(ProductMethod.ChangesRead, params)),
    file: async (params) =>
      changesFileResult(await session.request(ProductMethod.ChangesFile, params)),
    guideRead: async (params) =>
      changesGuideReadResult(
        await session.request(ProductMethod.ChangesGuideRead, params),
      ),
    guideSet: async (params) =>
      changesGuideSetResult(await session.request(ProductMethod.ChangesGuideSet, params)),
  }
}

const VERSION = /^[0-9a-f]{64}$/
const READY_FIELDS = [
  "version",
  "root",
  "repository",
  "files",
  "offset",
  "totals",
  "truncated",
] as const
const STATUSES: readonly string[] = Object.values(ChangedStatus)

/** Reads a `changes.read` answer, refusing anything off its schema. */
export function changesReadResult(value: unknown): ChangesReadResult {
  const invalid = () => new TypeError("Invalid changes.read answer")
  if (!isRecord(value) || typeof value.state !== "string") throw invalid()
  if (value.state !== "ready") {
    if (
      !["moved", "notRepository", "elsewhere", "folderMissing"].includes(value.state) ||
      Object.keys(value).length !== 1
    )
      throw invalid()
    return { state: value.state as ChangesReadResult["state"] }
  }
  if (
    !onlyKeys(value, ["state", ...READY_FIELDS], ["next"]) ||
    typeof value.version !== "string" ||
    !VERSION.test(value.version) ||
    typeof value.root !== "string" ||
    !count(value.offset) ||
    (Object.hasOwn(value, "next") &&
      (!count(value.next) || (value.next as number) <= (value.offset as number))) ||
    typeof value.truncated !== "boolean" ||
    !Array.isArray(value.files) ||
    !isRecord(value.repository) ||
    typeof value.repository.name !== "string" ||
    !isRecord(value.totals) ||
    !count(value.totals.files) ||
    !count(value.totals.additions) ||
    !count(value.totals.deletions)
  )
    throw invalid()
  value.files.forEach((file) => changedFile(file, invalid))
  return value as unknown as ChangesReadResult
}

function changedFile(value: unknown, invalid: () => Error): ChangedFile {
  if (
    !isRecord(value) ||
    !onlyKeys(value, [
      "path",
      "oldPath",
      "status",
      "additions",
      "deletions",
      "binary",
      "newBlob",
      "oldBlob",
      "largeStamp",
    ]) ||
    typeof value.path !== "string" ||
    !nullableString(value.oldPath) ||
    typeof value.status !== "string" ||
    !STATUSES.includes(value.status) ||
    !count(value.additions) ||
    !count(value.deletions) ||
    typeof value.binary !== "boolean" ||
    !nullableString(value.newBlob) ||
    !nullableString(value.oldBlob) ||
    !nullableString(value.largeStamp)
  )
    throw invalid()
  return value as unknown as ChangedFile
}

/** Reads a `changes.file` answer, refusing anything off its schema. */
export function changesFileResult(value: unknown): ChangesFileResult {
  const invalid = () => new TypeError("Invalid changes.file answer")
  if (!isRecord(value) || typeof value.state !== "string") throw invalid()
  switch (value.state) {
    case "ready":
      if (
        !onlyKeys(value, ["state", "size", "offset", "data"]) ||
        !count(value.size) ||
        !count(value.offset) ||
        typeof value.data !== "string"
      )
        throw invalid()
      break
    case "tooLarge":
      if (!onlyKeys(value, ["state", "limit"]) || !count(value.limit)) throw invalid()
      break
    case "binary":
    case "changed":
    case "missing":
    case "moved":
      if (!onlyKeys(value, ["state"])) throw invalid()
      break
    default:
      throw invalid()
  }
  return value as unknown as ChangesFileResult
}

/** Reads a `changes.guide.read` answer, refusing anything off its schema. */
export function changesGuideReadResult(value: unknown): ChangesGuideReadResult {
  const invalid = () => new TypeError("Invalid changes.guide.read answer")
  if (!isRecord(value) || !onlyKeys(value, [], ["root", "guide", "version"]))
    throw invalid()
  const kept = Object.hasOwn(value, "guide")
  if (
    kept !== Object.hasOwn(value, "version") ||
    (kept && !Object.hasOwn(value, "root")) ||
    (Object.hasOwn(value, "root") && typeof value.root !== "string") ||
    (kept && (typeof value.version !== "string" || !VERSION.test(value.version))) ||
    (kept && !guideShape(value.guide))
  )
    throw invalid()
  return value as ChangesGuideReadResult
}

/** Reads a `changes.guide.set` answer, refusing anything off its schema. */
export function changesGuideSetResult(value: unknown): ChangesGuideSetResult {
  if (
    !isRecord(value) ||
    !onlyKeys(value, ["root", "version"]) ||
    typeof value.root !== "string" ||
    typeof value.version !== "string" ||
    !VERSION.test(value.version)
  )
    throw new TypeError("Invalid changes.guide.set answer")
  return { root: value.root, version: value.version }
}

function guideShape(value: unknown): value is ChangeGuide {
  return (
    isRecord(value) &&
    isRecord(value.overview) &&
    Array.isArray(value.parts) &&
    (!Object.hasOwn(value, "smaller") || isRecord(value.smaller))
  )
}

function count(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0
}

function nullableString(value: unknown): boolean {
  return value === null || typeof value === "string"
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value)
}

function onlyKeys(
  value: Record<string, unknown>,
  required: readonly string[],
  optional: readonly string[] = [],
): boolean {
  return (
    Object.keys(value).every((key) => required.includes(key) || optional.includes(key)) &&
    required.every((key) => Object.hasOwn(value, key))
  )
}
