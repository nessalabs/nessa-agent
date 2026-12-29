import type { PersonRole } from "./page"

export type PersonState = "joined" | "invited"

export interface PagePerson {
  readonly personId: string
  readonly name: string
  readonly email?: string
  readonly role: PersonRole | "owner"
  readonly state: PersonState
  readonly here: boolean
  readonly revision: number
}

export interface PagePeople {
  readonly items: readonly PagePerson[]
  readonly next?: string
}
