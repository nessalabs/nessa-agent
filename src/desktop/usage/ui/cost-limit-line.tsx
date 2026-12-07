import type { LimitScope } from "../model/limits"

export function costLimitWords(kind: LimitScope["kind"]) {
  if (kind === "person") return "A personal cost limit was reached."
  return kind === "team"
    ? "This team reached its cost limit."
    : "This organization reached its cost limit."
}
