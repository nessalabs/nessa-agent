/** Who can own a project in the sample workspace, and the people its team holds. */
import type { OwnerPeople } from "../../application/ports"
import type { OwnerOption } from "../../model/channel-draft"

const people = ["Mira Lang", "Arjun Rao", "Lena Fox"]

export const sampleOwners: {
  readonly choices: readonly OwnerOption[]
  readonly reached: OwnerPeople
} = {
  choices: [
    { owner: { kind: "person", id: "person-0" }, name: null, people: 1 },
    { owner: { kind: "group", id: "design" }, name: "Design", people: people.length },
  ],
  reached: {
    complete: true,
    people: people.map((displayName, at) => ({
      principalId: `person-${at}`,
      displayName,
      you: at === 0,
    })),
  },
}
