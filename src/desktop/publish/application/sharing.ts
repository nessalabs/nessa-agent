import { refusalOf } from "../../cloud/model/refusal"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { PublishedPage } from "../model/page"
import type { ShareRead } from "../model/share"
import { readEveryone } from "./building"
import type { PublishSource } from "./ports"

export type SharingSubject =
  { readonly artifact: ArtifactRef } | { readonly pageId: string }

export async function readSharing(
  source: PublishSource,
  subject: SharingSubject,
): Promise<ShareRead> {
  if ("pageId" in subject) return withPeople(source, await source.page(subject.pageId))
  const standing = await source.standing(subject.artifact)
  return standing.kind === "page"
    ? withPeople(source, standing.page)
    : { standing, people: [], clash: null }
}

async function withPeople(
  source: PublishSource,
  page: PublishedPage,
): Promise<ShareRead> {
  const [people, building] = await Promise.all([
    readEveryone(source, page.pageId).catch((cause: unknown) => {
      if (refusalOf(cause).kind === "not_available") return null
      throw cause
    }),
    page.kind === "app" ? source.building(page) : { page, clash: null },
  ])
  return {
    standing: { kind: "page", page: building.page },
    people,
    clash: building.clash,
  }
}
