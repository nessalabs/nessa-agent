import { isViewOpens, type ViewOpens } from "../../../model/view-opens"
import { copyJson } from "./json-rpc"

export interface OpenAsk {
  readonly reference: unknown
  readonly opens?: ViewOpens
}

export function openAsk(params: unknown): OpenAsk | undefined {
  const copy = copyJson(params)
  if (typeof copy !== "object" || copy === null || Array.isArray(copy)) return undefined
  const { opens, ...reference } = copy as { readonly opens?: unknown }
  if (opens === undefined) return { reference }
  return isViewOpens(opens) ? { reference, opens } : undefined
}
