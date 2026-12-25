import {
  CallFailed,
  FileMismatch,
  refusalCode,
  type ClientFiles,
  type SessionErrorCode,
} from "@nessa/client/internal"
import { HeldFileReadError } from "../../application/ports"
import type { HeldFile, HeldFileFailure } from "../../model"

const refusals: Partial<Record<SessionErrorCode, HeldFileFailure>> = {
  attachment_not_found: "not-held",
  session_deleted: "deleted",
}

function failureOf(error: unknown): HeldFileFailure {
  if (error instanceof CallFailed && error.cause instanceof FileMismatch) return "damaged"
  const code = refusalCode(error)
  return code !== undefined && Object.hasOwn(refusals, code)
    ? (refusals[code as SessionErrorCode] ?? "unavailable")
    : "unavailable"
}

/**
 * `waiting`, or a rejection as soon as `signal` aborts: a client still
 * connecting may take as long as its connection does, and a file nobody
 * shows any more does not wait for it.
 */
function unlessAborted<T>(waiting: Promise<T>, signal: AbortSignal): Promise<T> {
  if (signal.aborted) return Promise.reject(signal.reason)
  return new Promise((resolve, reject) => {
    const abandon = () => reject(signal.reason)
    signal.addEventListener("abort", abandon, { once: true })
    waiting
      .then(resolve, reject)
      .finally(() => signal.removeEventListener("abort", abandon))
  })
}

export function heldFileReader(
  files: () => Pick<ClientFiles, "read"> | Promise<Pick<ClientFiles, "read">>,
): (
  holder: string | { readonly artifactId: string },
  file: HeldFile,
  signal: AbortSignal,
) => Promise<Blob> {
  return async (holder, { digest, mediaType: mimeType, size }, signal) => {
    try {
      const client = await unlessAborted(Promise.resolve().then(files), signal)
      const held =
        typeof holder === "string"
          ? { sessionId: holder }
          : { artifactId: holder.artifactId }
      return await client.read({ ...held, digest, mediaType: mimeType, size }, { signal })
    } catch (error) {
      throw new HeldFileReadError(failureOf(error), error)
    }
  }
}
