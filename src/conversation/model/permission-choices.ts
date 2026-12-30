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
  if (ask.browser || ask.origin.kind === "mcpApp") return true
  const { server } = askedTool(ask)
  return server !== undefined && !builtIn(server)
}

export function askChoices(ask: PermissionAsk): AskChoices {
  const first = (effect: PermissionChoice["effect"], remembers: boolean) =>
    ask.options.find(
      (option) => option.effect === effect && option.remembers === remembers,
    )
  const covering = sayWhatTheyCover(ask)
  const lasting = (effect: PermissionChoice["effect"]) => {
    if (ask.push || ask.publish) return undefined
    const saved = ask.options.find(
      (option) => option.effect === effect && nessaLasting.has(option.id),
    )
    return saved ?? (covering ? first(effect, true) : undefined)
  }
  const allow = first("allow", false)
  const deny = first("deny", false)
  const always = lasting("allow") ?? (allow ? undefined : first("allow", true))
  const never = lasting("deny")
  return {
    ...(allow ? { allow } : {}),
    ...(deny ? { deny } : {}),
    ...(always ? { always } : {}),
    ...(never ? { never } : {}),
  }
}

export function offeredChoices<Choice extends PermissionChoice>(
  ask: Pick<PermissionAsk, "push" | "publish"> & { readonly options: readonly Choice[] },
): readonly Choice[] {
  const once = ask.options.filter((option) => !option.remembers)
  const alwaysAsks =
    (ask.push !== undefined || ask.publish !== undefined) &&
    once.some((option) => option.effect === "allow")
  const lasting = ask.options.filter(
    (option) => option.remembers && !(alwaysAsks && option.effect === "allow"),
  )
  return [
    ...once,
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
