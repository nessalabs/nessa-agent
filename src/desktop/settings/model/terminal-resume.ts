export interface ResumeRule {
  readonly program: string
  readonly action: "allow" | "never"
  readonly folder?: string
  readonly args?: string[]
}

export interface KeptProgram {
  readonly command: string
  readonly comesBack: boolean
}

export interface RuleDraft {
  readonly program: string
  readonly folder: string
  readonly args: string
  readonly action: "allow" | "never"
}

export function draftRule(draft: RuleDraft): ResumeRule {
  const folder = draft.folder.trim()
  const args = draft.args.split(/\s+/).filter(Boolean)
  return {
    program: draft.program.trim(),
    action: draft.action,
    ...(folder ? { folder } : {}),
    ...(args.length ? { args } : {}),
  }
}

export type RefusedPart = "program" | "folder" | "args" | "count"

export class RuleRefused extends Error {
  readonly part: RefusedPart

  constructor(part: RefusedPart) {
    super(`Terminal resume rule refused (${part})`)
    this.part = part
    this.name = "RuleRefused"
  }
}

export function refusalMessage(part: RefusedPart): string {
  switch (part) {
    case "program":
      return "Name a program, such as nvim, or its full path starting with /."
    case "folder":
      return "A folder starts with /, such as /Users/you/code."
    case "args":
      return "Too many arguments, or one is too long."
    case "count":
      return "That is as many rules as Nessa keeps. Remove one first."
  }
}

export function describeRule(rule: ResumeRule): string {
  const parts: string[] = [rule.action === "never" ? "Never" : "Allow"]
  if (rule.program === "*") parts[0] += " every program"
  if (rule.folder) parts.push(`in ${rule.folder}`)
  if (rule.args?.length) parts.push(`with ${rule.args.join(" ")}`)
  return parts.join(" · ")
}

export function savedProgramDetail(saved: KeptProgram): string {
  const fate = saved.comesBack
    ? "Comes back after a restart"
    : "Won’t come back: no rule allows it, or resume is off"
  return `${saved.command} · ${fate}`
}
