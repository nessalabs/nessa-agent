export type DefinitionKind = "agent" | "skill"

export interface DefinitionLook {
  color: string
  picture: string
}

export interface DefinitionSkill {
  name: string
  version?: number
}

export interface DefinitionRuns {
  agent?: string
  model?: string
  effort?: string
  skills: DefinitionSkill[]
}

export type DefinitionProblem =
  | "missing"
  | "unreadable"
  | "unknown_field"
  | "path"
  | "twice"
  | "too_many"
  | "too_large"
  | "other_name"

export interface DefinitionInvalidDetails {
  problem: DefinitionProblem
  file: string
  field?: string
}

export interface Ref {
  readonly kind: DefinitionKind
  readonly name: string
}

export type Saved = Ref & {
  readonly description: string
  readonly latest: number
  readonly inUse: number
  readonly archived: boolean
  readonly changedAtMs: number
  readonly look?: DefinitionLook
  readonly turns: number
  readonly runs?: DefinitionRuns
}

export const sameRef = (a: Ref, b: Ref) => a.kind === b.kind && a.name === b.name

export const refKey = ({ kind, name }: Ref) => `${kind}/${name}`

export const mainFile = (kind: DefinitionKind) =>
  kind === "agent" ? "AGENT.md" : "SKILL.md"

export function titleOf(name: string): string {
  const words = name.replace(/[-_]+/g, " ").trim()
  return words.charAt(0).toUpperCase() + words.slice(1)
}

export function nameFrom(typed: string, longest: number): string {
  return typed
    .normalize("NFKD")
    .replace(/\p{M}+/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .slice(0, longest)
    .replace(/^-+|-+$/g, "")
}

export function freeName(
  name: string,
  taken: readonly string[],
  longest: number,
): string {
  for (let count = 2; ; count += 1) {
    const end = `-${count}`
    const next = `${name.slice(0, longest - end.length).replace(/-+$/, "")}${end}`
    if (!taken.includes(next)) return next
  }
}

export const noRuns: DefinitionRuns = { skills: [] }

export function withSkill(runs: DefinitionRuns, name: string): DefinitionRuns {
  return runs.skills.some((skill) => skill.name === name)
    ? { ...runs, skills: runs.skills.filter((skill) => skill.name !== name) }
    : { ...runs, skills: [...runs.skills, { name }] }
}

export const hasSkill = (runs: DefinitionRuns | undefined, name: string) =>
  runs?.skills.some((skill) => skill.name === name) ?? false
