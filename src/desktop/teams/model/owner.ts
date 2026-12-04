export type OwnerKind = "person" | "group"

export interface TeamOwner {
  readonly kind: OwnerKind
  readonly id: string
}

export interface OwnerChoice {
  readonly owner: TeamOwner
  readonly name: string
  readonly people?: number
  readonly current?: boolean
  readonly outside?: boolean
}

export interface TeamPerson {
  readonly principalId: string
  readonly membershipId?: string
  readonly name: string
  readonly displayName?: string
  readonly revision?: number
  readonly admin?: boolean
  readonly you?: boolean
}

export interface OwnedWork {
  readonly id: string
  readonly name: string
  readonly chats: number
  readonly issues: number
}

export function sameOwner(a: TeamOwner, b: TeamOwner): boolean {
  return a.kind === b.kind && a.id === b.id
}

export function ownerKey(owner: TeamOwner): string {
  return `${owner.kind}:${owner.id}`
}

export function peopleCount(count: number): string {
  return count === 1 ? "1 person" : `${count} people`
}

export function countOf(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? "" : "s"}`
}

export const UNNAMED_PERSON = "Unnamed person"

export function personName(person: {
  readonly you?: boolean
  readonly displayName?: string | null
}): string {
  if (person.you) return "You"
  return person.displayName ?? UNNAMED_PERSON
}
