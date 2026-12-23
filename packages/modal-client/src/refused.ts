import {
  AlreadyExistsError,
  InvalidError,
  NotFoundError,
  ResourceExhaustedError,
  SandboxTerminatedError,
} from "modal"

import type { Refused } from "./ask"

const byCode = new Map<number, Refused["kind"]>([
  [3, "rejected"],
  [5, "notFound"],
  [7, "keyRefused"],
  [8, "quota"],
  [9, "rejected"],
  [16, "keyRefused"],
])

export function refused(error: unknown): Refused {
  const detail = error instanceof Error ? error.message : String(error)
  if (error instanceof ResourceExhaustedError) return { kind: "noRoom", detail }
  if (error instanceof NotFoundError || error instanceof SandboxTerminatedError)
    return { kind: "notFound", detail }
  if (error instanceof InvalidError || error instanceof AlreadyExistsError)
    return { kind: "rejected", detail }
  const code =
    typeof error === "object" && error !== null && "code" in error ? error.code : null
  const kind = typeof code === "number" ? byCode.get(code) : undefined
  return { kind: kind ?? "lost", detail }
}
