import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { CloudPart } from "../../cloud/application/ports"
import type { PageClash } from "../model/clash"
import type {
  ContentCopies,
  PageReleases,
  PublishedPage,
  PublishedPages,
  PublishStanding,
} from "../model/page"
import type { PageChange } from "../model/page-change"
import type { PagePeople } from "../model/people"
import type { PageVisits } from "../model/visits"

export interface PublishSource extends CloudPart<PageChange> {
  standing(artifact: ArtifactRef): Promise<PublishStanding>
  pages(after?: string): Promise<PublishedPages>
  page(pageId: string): Promise<PublishedPage>
  releases(pageId: string, after?: string): Promise<PageReleases>
  people(pageId: string, after?: string): Promise<PagePeople>
  clash(pageId: string): Promise<PageClash | null>
  visits(pageId: string): Promise<PageVisits>
  contentCopies(pageId: string, after?: string): Promise<ContentCopies>
}
