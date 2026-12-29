import { UNNAMED_PERSON } from "../../../conversation"
import type { TeamPerson, TeamTree } from "../../teams"
import type { LimitScope } from "../../usage"

export interface KnownNames {
  readonly tree: TeamTree | undefined
  readonly people: readonly TeamPerson[] | undefined
}

export function isGone(scope: LimitScope, { tree, people }: KnownNames): boolean {
  if (scope.kind === "team") return tree !== undefined && !tree.byId.has(scope.id)
  if (scope.kind === "person")
    return people !== undefined && !people.some((each) => each.principalId === scope.id)
  return false
}

export function scopeName(scope: LimitScope, { tree, people }: KnownNames): string {
  if (scope.kind === "organization") return tree?.root.name ?? ""
  if (scope.kind === "team") {
    if (!tree) return "Unnamed group"
    return tree.byId.get(scope.id)?.name ?? "Deleted group"
  }
  if (!people) return UNNAMED_PERSON
  return people.find((each) => each.principalId === scope.id)?.name ?? "Former member"
}
