import type { Hold } from "../application/ask-bar"

export function holdOf(told: unknown): Hold {
  const { phase, id, seen }: Record<string, unknown> =
    typeof told === "object" && told !== null ? { ...told } : {}
  if (typeof id !== "number") throw new Error("the host told a hold without its number")
  if (phase === "held" && typeof seen === "boolean") return { phase, id, seen }
  if (phase === "let-go" || phase === "cancelled") return { phase, id }
  throw new Error("the host told an unknown hold")
}
