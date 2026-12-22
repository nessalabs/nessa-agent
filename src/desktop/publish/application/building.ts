import { CloudRefused } from "../../cloud/model/refusal"
import type { BringFrom, Brought } from "../model/bring"
import type { Building } from "../model/building"
import type { PagePerson } from "../model/people"
import type { PublishSource } from "./ports"

export async function readBuilding(
  source: Pick<PublishSource, "page" | "clash">,
  pageId: string,
): Promise<Building> {
  const page = await source.page(pageId)
  return { page, clash: await source.clash(pageId) }
}

export async function readEveryone(
  source: Pick<PublishSource, "people">,
  pageId: string,
): Promise<readonly PagePerson[]> {
  const people: PagePerson[] = []
  const asked = new Set<string>()
  let after: string | undefined
  do {
    const some = await source.people(pageId, after)
    people.push(...some.people)
    after = some.next
    if (after !== undefined && asked.has(after))
      throw new CloudRefused({ kind: "malformed" })
    if (after !== undefined) asked.add(after)
  } while (after !== undefined)
  return people
}

export interface Bringing {
  readonly read: () => Promise<Brought | null>
  readonly change: (requestId: string, from: BringFrom) => Promise<void>
}

export function bringing(source: Pick<PublishSource, "bring">): Bringing {
  let brought: Brought | null = null
  return {
    read: async () => brought,
    change: async (requestId, from) => {
      brought = await source.bring(requestId, from)
    },
  }
}
