import {
  productMethodRules,
  productTimeLimits,
} from "../generated/product-method-rules.js"

const { ordinaryMs, travelMs } = productTimeLimits

export const ordinaryWaitMs = ordinaryMs + travelMs

export function longestWait(method: string, params: unknown): number | undefined {
  const limit = Object.hasOwn(productMethodRules, method)
    ? productMethodRules[method].answeredWithin
    : undefined
  if (limit === undefined) return undefined
  const given = (params ?? {}) as { readonly [name: string]: unknown }
  if (limit.with?.every((name) => (given[name] ?? false) === false)) return undefined
  const more = limit.plusSeconds === undefined ? 0 : given[limit.plusSeconds]
  if (typeof more !== "number" || !Number.isFinite(more)) return undefined
  return limit.ms + more * 1000 + travelMs
}

export const conversationWorkspaceTimeoutMs =
  longestWait("conversation.send", {}) ?? ordinaryWaitMs
