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

export function askChoices(ask: PermissionAsk): AskChoices {
  const first = (effect: PermissionChoice["effect"], remembers: boolean) =>
    ask.options.find(
      (option) => option.effect === effect && option.remembers === remembers,
    )
  const lasting = (effect: PermissionChoice["effect"]) =>
    ask.options.find(
      (option) => option.effect === effect && nessaLasting.has(option.id),
    ) ?? first(effect, true)
  const allow = first("allow", false)
  const deny = first("deny", false)
  const always = lasting("allow")
  const never = lasting("deny")
  return {
    ...(allow ? { allow } : {}),
    ...(deny ? { deny } : {}),
    ...(always ? { always } : {}),
    ...(never ? { never } : {}),
  }
}

export function offeredChoices<Choice extends PermissionChoice>(
  options: readonly Choice[],
): readonly Choice[] {
  const lasting = options.filter((option) => option.remembers)
  return [
    ...options.filter((option) => !option.remembers),
    ...lasting.filter((option) => nessaLasting.has(option.id)),
    ...lasting.filter((option) => !nessaLasting.has(option.id)),
  ]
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
    builtIn(server) ||
    !nessaLasting.has(choice.id)
  )
    return [named(choice.label)]
  return [
    choice.effect === "allow" ? "Always allow “" : "Never allow “",
    named(plainName(tool)),
    "” in ",
    named(serverName(server)),
  ]
}
