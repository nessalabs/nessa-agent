import type { LimitScope } from "../model/limits"

export function costLimitWords(kind: LimitScope["kind"]) {
  if (kind === "person") return "A personal cost limit was reached."
  return kind === "team"
    ? "This group reached its cost limit."
    : "This team reached its cost limit."
}
