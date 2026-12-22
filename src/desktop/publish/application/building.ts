import type { BringFrom, Brought } from "../model/bring"
import type { Building } from "../model/building"
import type { PageClash } from "../model/clash"
import type { PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import { everyRow } from "./every-row"
import type { PublishSource } from "./ports"

export async function readBuilding(
  source: Pick<PublishSource, "page" | "clash">,
  pageId: string,
): Promise<Building> {
  const page = await source.page(pageId)
  return { page, clash: await readClash(source, page) }
}

export function readClash(
  source: Pick<PublishSource, "clash">,
  seen: Pick<PublishedPage, "pageId">,
): Promise<PageClash | null> {
  return source.clash(seen.pageId)
}

export async function readEveryone(
  source: Pick<PublishSource, "people">,
  pageId: string,
): Promise<readonly PagePerson[]> {
  return everyRow(async (after) => {
    const { people, next } = await source.people(pageId, after)
    return { rows: people, next }
  })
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
