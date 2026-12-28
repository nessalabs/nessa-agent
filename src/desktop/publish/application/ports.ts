import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { CloudPart } from "../../cloud/application/ports"
import type { BringFrom, Brought } from "../model/bring"
import type { Building } from "../model/building"
import type {
  ContentCopies,
  PageReleases,
  PublishedArtifacts,
  PublishedPage,
  PublishedPages,
  PublishStanding,
} from "../model/page"
import type { PageChange } from "../model/page-change"
import type { PagePeople } from "../model/people"
import type { VisitDay, VisitSpan } from "../model/visits"

export interface PublishSource extends CloudPart<PageChange> {
  standing(artifact: ArtifactRef): Promise<PublishStanding>
  publishedAmong(artifacts: readonly ArtifactRef[]): Promise<PublishedArtifacts>
  pages(gatewayId: string, after?: string): Promise<PublishedPages>
  page(pageId: string): Promise<PublishedPage>
  releases(pageId: string, after?: string): Promise<PageReleases>
  people(pageId: string, after?: string): Promise<PagePeople>
  building(page: PublishedPage): Promise<Building>
  visits(pageId: string, span: VisitSpan): Promise<readonly VisitDay[]>
  contentCopies(pageId: string, after?: string): Promise<ContentCopies>
  bring(requestId: string, from: BringFrom): Promise<Brought>
}
