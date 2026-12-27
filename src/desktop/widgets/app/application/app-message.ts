import { mcpAppRequestProblem } from "@nessa/client/internal"
import type { JsonObject } from "../model/json-rpc"
import { contentText } from "../model/messages"

export function appMessageText(
  content: readonly JsonObject[],
):
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "invalid"; readonly reason: string } {
  const text = contentText(content)
  const problem = mcpAppRequestProblem.message(text)
  return problem ? { kind: "invalid", reason: problem } : { kind: "text", text }
}
