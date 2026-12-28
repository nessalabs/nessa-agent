import { CallFailed } from "@nessa/client/internal"
import type { CloudRefusal } from "../../model/refusal"

export function notAnswered(cause: unknown): CloudRefusal {
  return {
    kind:
      cause instanceof CallFailed && cause.reason === "unreadable"
        ? "malformed"
        : "unanswered",
  }
}
