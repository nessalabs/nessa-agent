import { askedTool, builtIn } from "./asked-tool"
import type { PermissionAsk, PermissionChoice } from "./permission-ask"
import { plainName, serverName } from "./permission-words"
import { named, type Said } from "./said"

export interface AskChoices {
  readonly allow?: PermissionChoice
  readonly deny?: PermissionChoice
  readonly always?: PermissionChoice
  readonly never?: PermissionChoice
}

const nessaLasting: ReadonlySet<string> = new Set([
  "nessa.remember.allow",
  "nessa.remember.deny",
])

function sayWhatTheyCover(ask: PermissionAsk): boolean {
  if (ask.push || ask.publish) return false
  if (ask.browser || ask.origin.kind === "mcpApp") return true
  const { server } = askedTool(ask)
  return server !== undefined && !builtIn(server)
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

export function allowedTogether(ask: PermissionAsk): boolean {
  if (ask.push || ask.publish || askChoices(ask).allow === undefined) return false
  const { server, tool } = askedTool(ask)
  return !(builtIn(server) && tool === "run_with_secrets")
}

export function lastingLabel(ask: PermissionAsk, choice: PermissionChoice): Said {
  const { server, tool } = askedTool(ask)
  if (
    ask.browser ||
    ask.origin.kind === "mcpApp" ||
    server === undefined ||
    !nessaLasting.has(choice.id)
  )
    return [named(choice.label)]
  return [
    choice.effect === "allow" ? "Always allow “" : "Never allow “",
    named(plainName(tool)),
    "” from ",
    named(serverName(server)),
    " in this project",
  ]
}
