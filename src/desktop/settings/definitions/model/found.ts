import {
  refKey,
  type DefinitionInvalidDetails,
  type DefinitionKind,
  type DefinitionSkill,
  type Ref,
} from "./definition"

export type DefinitionSource = string

export type DefinitionFieldFate = "same" | "changed" | "kept_aside" | "dropped"

export interface DefinitionFieldReport {
  readonly field: string
  readonly fate: DefinitionFieldFate
}

export interface DefinitionFoundReady {
  readonly name: string
  readonly description: string
  readonly standing: "new" | "changed" | "same"
  readonly latest: number
  readonly archived: boolean
  readonly fields: readonly DefinitionFieldReport[]
  readonly needs: readonly DefinitionSkill[]
  readonly leftOut: number
}

export interface DefinitionFound {
  readonly id: string
  readonly kind: DefinitionKind
  readonly source: DefinitionSource
  readonly origin?: string
  readonly ready?: DefinitionFoundReady
  readonly problem?: DefinitionInvalidDetails
}

export type Addable = Ref & {
  readonly id: string
  readonly source: DefinitionSource
  readonly origin?: string
  readonly ready: DefinitionFoundReady
}

export type Unusable = {
  readonly id: string
  readonly kind: DefinitionFound["kind"]
  readonly source: DefinitionSource
  readonly problem: DefinitionInvalidDetails
}

export interface OnComputer {
  readonly addable: readonly Addable[]
  readonly unusable: readonly Unusable[]
  readonly unread: readonly DefinitionSource[]
}

export function onComputer(
  items: readonly DefinitionFound[],
  unread: readonly DefinitionSource[],
): OnComputer {
  const addable: Addable[] = []
  const unusable: Unusable[] = []
  const taken = new Set<string>()
  for (const { id, kind, source, origin, ready, problem } of items) {
    if (problem) unusable.push({ id, kind, source, problem })
    if (!ready || ready.standing === "same" || ready.archived) continue
    const item = { id, kind, source, origin, name: ready.name, ready }
    if (taken.has(refKey(item))) continue
    taken.add(refKey(item))
    addable.push(item)
  }
  return { addable, unusable, unread }
}

export interface FoundGroup {
  readonly publisher: string | undefined
  readonly items: readonly Addable[]
}

const publisherOf = ({ origin }: Addable) => {
  if (origin === undefined) return undefined
  const [first, second] = origin.split("/")
  return first.includes(".") && second ? `${first}/${second}` : first
}

export function byPublisher(items: readonly Addable[]): readonly FoundGroup[] {
  const groups = new Map<string, { publisher: string | undefined; items: Addable[] }>()
  for (const item of items) {
    const publisher = publisherOf(item)
    const key = publisher?.toLowerCase() ?? ""
    const group = groups.get(key)
    if (group) group.items.push(item)
    else groups.set(key, { publisher, items: [item] })
  }
  return [...groups]
    .sort(([one], [other]) =>
      one === "" ? 1 : other === "" ? -1 : one.localeCompare(other),
    )
    .map(([, group]) => group)
}

const ofKind = (found: OnComputer, kind: DefinitionKind): OnComputer => ({
  addable: found.addable.filter((item) => item.kind === kind),
  unusable: found.unusable.filter((item) => item.kind === kind),
  unread: found.unread,
})

export const foundOf = (found: OnComputer, kind: DefinitionKind) => {
  const own = ofKind(found, kind)
  return own.addable.length + own.unusable.length + own.unread.length > 0
    ? own
    : undefined
}

export function allWithSkills(
  items: readonly Addable[],
  among: readonly Addable[],
): readonly Addable[] {
  return skillsFirst([...new Set(items.flatMap((item) => withItsSkills(item, among)))])
}

export function skillsFirst(items: readonly Addable[]): readonly Addable[] {
  return [
    ...items.filter(({ kind }) => kind === "skill"),
    ...items.filter(({ kind }) => kind === "agent"),
  ]
}

export function missingSkills(
  item: Addable,
  among: readonly Addable[],
): readonly DefinitionSkill[] {
  return item.ready.needs.filter(
    (need) => need.version !== undefined || skillNamed(need.name, among) === undefined,
  )
}

const skillNamed = (name: string, among: readonly Addable[]) =>
  among.find((each) => each.kind === "skill" && each.name === name)

export function withItsSkills(
  item: Addable,
  among: readonly Addable[],
): readonly Addable[] {
  return [...item.ready.needs.flatMap((need) => skillNamed(need.name, among) ?? []), item]
}

export const fieldsThatChange = (item: Addable): readonly DefinitionFieldReport[] =>
  item.ready.fields.filter(({ fate }) => fate !== "same")
