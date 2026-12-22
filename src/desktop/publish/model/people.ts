import type { PersonRole } from "./page"

export type PersonState = "joined" | "invited" | "waiting_for_key"

export interface PagePerson {
  readonly personId: string
  readonly name: string
  readonly email?: string
  readonly role: PersonRole | "owner"
  readonly state: PersonState
  readonly here: boolean
  readonly checkCode?: string
  readonly change: number
}

export interface PagePeople {
  readonly people: readonly PagePerson[]
  readonly next?: string
}
