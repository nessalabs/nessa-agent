import type { PublishSource } from "../application/ports"
import type { PageClash } from "../model/clash"

export async function clashIn(
  source: Pick<PublishSource, "page" | "building">,
  pageId: string,
): Promise<PageClash | null> {
  return (await source.building(await source.page(pageId))).clash
}
