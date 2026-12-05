export const UNNAMED_PERSON = "Unnamed person"

export function personName(person: {
  readonly you?: boolean
  readonly displayName?: string | null
}): string {
  if (person.you) return "You"
  return person.displayName ?? UNNAMED_PERSON
}
