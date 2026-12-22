import { useHeld, type HeldControls } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import type { PublishSource } from "../application/ports"
import type { PublishStanding } from "../model/page"
import type { PageChange } from "../model/page-change"
import type { PagePerson } from "../model/people"
import type { ShareRead } from "../model/share"

export type SharingSubject =
  { readonly artifact: ArtifactRef } | { readonly pageId: string }

export type Sharing = HeldControls<ShareRead, PageChange>

export async function everyRow<T>(
  read: (
    after?: string,
  ) => Promise<{ readonly rows: readonly T[]; readonly next?: string }>,
): Promise<readonly T[]> {
  const rows: T[] = []
  let after: string | undefined
  do {
    const answer = await read(after)
    rows.push(...answer.rows)
    after = answer.next
  } while (after !== undefined)
  return rows
}

export function everyPerson(
  source: PublishSource,
  pageId: string,
): Promise<readonly PagePerson[]> {
  return everyRow(async (after) => {
    const { people, next } = await source.people(pageId, after)
    return { rows: people, ...(next === undefined ? {} : { next }) }
  })
}

async function readSharing(
  source: PublishSource,
  subject: SharingSubject,
): Promise<ShareRead> {
  const standing: PublishStanding =
    "pageId" in subject
      ? { kind: "page", page: await source.page(subject.pageId) }
      : await source.standing(subject.artifact)
  if (standing.kind === "no_page") return { standing, people: [], clash: null }
  const { pageId, kind } = standing.page
  const [people, clash] = await Promise.all([
    everyPerson(source, pageId),
    kind === "app" ? source.clash(pageId) : null,
  ])
  return { standing, people, clash }
}

export function useSharing(source: PublishSource, subject: SharingSubject): Sharing {
  const key =
    "pageId" in subject
      ? `page:${subject.pageId}`
      : `artifact:${artifactRefKey(subject.artifact)}`
  return useHeld<ShareRead, PageChange>(key, {
    read: () => readSharing(source, subject),
    change: (requestId, change) => source.change(requestId, change),
    follow: (changed) => source.follow(changed),
  })
}

export function dropRefusal({ change, dismiss }: Sharing): void {
  if (change.kind === "refused") dismiss()
}
