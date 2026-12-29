import { plainName, nessaServer, toolNamed } from "./permission-words"
import type { PermissionAsk, PermissionChoice } from "./permission-ask"
import { jsonObject } from "./tool-input"

export interface AskChoices {
  readonly allow?: PermissionChoice
  readonly deny?: PermissionChoice
  readonly always?: PermissionChoice
  readonly never?: PermissionChoice
}

function sayWhatTheyCover(ask: PermissionAsk): boolean {
  if (ask.push || ask.publish) return false
  if (ask.browser || ask.origin.kind === "mcpApp") return true
  const { server } = toolNamed(ask.toolName, jsonObject(ask.argumentsJson) ?? {})
  return server !== undefined && !nessaServer(server)
}

export function askChoices(ask: PermissionAsk): AskChoices {
  const first = (effect: PermissionChoice["effect"], remembers: boolean) =>
    ask.options.find(
      (option) => option.effect === effect && option.remembers === remembers,
    )
  const lasting = sayWhatTheyCover(ask)
  const allow = first("allow", false)
  const deny = first("deny", false)
  const always = lasting || !allow ? first("allow", true) : undefined
  const never = lasting ? first("deny", true) : undefined
  return {
    ...(allow ? { allow } : {}),
    ...(deny ? { deny } : {}),
    ...(always ? { always } : {}),
    ...(never ? { never } : {}),
  }
}

export function lastingLabel(ask: PermissionAsk, choice: PermissionChoice): string {
  if (ask.browser || ask.origin.kind === "mcpApp") return choice.label
  const { tool } = toolNamed(ask.toolName, jsonObject(ask.argumentsJson) ?? {})
  const verb = choice.effect === "allow" ? "Always allow" : "Never allow"
  return `${verb} “${plainName(tool)}” in this project`
}
