import {
  pageBounds,
  type Page,
  type PageLiveRelease,
  type PageRelease as WireRelease,
  type PagesGetStandingResult,
  type PageSummary as WireSummary,
} from "@nessa/client/internal"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import type { PageClash } from "../../model/clash"
import {
  tidyAddressName,
  withReady,
  type AddressOffer,
  type PageDraft,
  type PageKind,
  type PageRelease,
  type PageSummary,
  type PublishedPage,
  type PublishRules,
  type ReadyVersion,
} from "../../model/page"
import type { VisitDay, VisitSpan } from "../../model/visits"
import type { ArtifactHere } from "./artifact-here"

const pagesHost = "nessa.page"
const pageFile = /\.(?:html?|md|markdown)$/i
const dayLasts = 24 * 60 * 60_000

export interface AroundPage {
  readonly here: ArtifactHere | undefined
  readonly standing: PagesGetStandingResult | undefined
  readonly lastLive: WireRelease | undefined
  readonly username: string | undefined
}

export function pageKindOf({ kind }: ArtifactHere): PageKind | undefined {
  if (kind === "page") return "app"
  return kind === "document" ? "doc" : undefined
}

export function addressFor(title: string, username: string | undefined): AddressOffer {
  const longest = pageBounds.nameCharacters
  const words = tidyAddressName(title.replace(pageFile, "")).replace(/^-/, "")
  return {
    suggested: words.slice(0, longest).replace(/-$/, ""),
    ending: username === undefined ? `.${pagesHost}` : `-${username}.${pagesHost}`,
    longest,
  }
}

export function firstRules(kind: PageKind): PublishRules {
  return {
    options: { copies: false, searchable: false },
    together: true,
    anyone: kind === "app" ? "edit" : "view",
  }
}

export function lastLiveOf(releases: readonly WireRelease[]): WireRelease | undefined {
  return releases.reduce<WireRelease | undefined>(
    (last, each) =>
      each.lastLiveAtMs !== undefined && each.lastLiveAtMs > (last?.lastLiveAtMs ?? -1)
        ? each
        : last,
    undefined,
  )
}

export function summaryOf(gatewayId: string, summary: WireSummary): PageSummary {
  const { artifactId, release, artifactVersion, publishedAtMs: publishedAt } = summary
  return {
    pageId: qualifyEntityId(gatewayId, summary.pageId),
    ...(artifactId === undefined ? {} : { artifact: { gatewayId, artifactId } }),
    name: summary.title,
    kind: summary.kind,
    url: summary.url,
    ...(summary.link === undefined ? {} : { link: summary.link }),
    state: summary.state,
    access: summary.access,
    ...(release === undefined ? {} : { releaseId: release }),
    ...(artifactVersion === undefined ? {} : { liveVersion: artifactVersion }),
    ...(publishedAt === undefined ? {} : { publishedAt }),
    change: summary.revision,
    yourRole: summary.role,
  }
}

const SOMEONE = "Someone"

function draftOf(
  gatewayId: string,
  { release, artifactId, artifactVersion, ...draft }: NonNullable<Page["draft"]>,
): PageDraft {
  return {
    ...draft,
    by: draft.by ?? SOMEONE,
    releaseId: release,
    ...(artifactId === undefined ? {} : { artifact: { gatewayId, artifactId } }),
    ...(artifactVersion === undefined ? {} : { version: artifactVersion }),
  }
}

function lastSeen(lastLive: WireRelease | undefined) {
  if (!lastLive) return {}
  const { release, artifactVersion, lastLiveAtMs: lastLiveAt } = lastLive
  return {
    releaseId: release,
    ...(artifactVersion === undefined ? {} : { liveVersion: artifactVersion }),
    ...(lastLiveAt === undefined ? {} : { publishedAtMs: lastLiveAt }),
  }
}

function readyOf(
  here: ArtifactHere | undefined,
  liveVersion: number | undefined,
  standing: PagesGetStandingResult | undefined,
): ReadyVersion | undefined {
  if (!here) return undefined
  const version = standing?.newest ?? here.version
  const isNewer = liveVersion === undefined ? !standing?.published : version > liveVersion
  return isNewer ? { version, at: here.recordedAtMs } : undefined
}

export function pageAt(
  page: PublishedPage,
  here: ArtifactHere | undefined,
  standing: PagesGetStandingResult,
): PublishedPage {
  const { hasLive: _before, ...rest } = withReady(
    page,
    readyOf(here, page.liveVersion, standing),
  )
  const saysHasLive = page.liveVersion === undefined && standing.hasLive
  return { ...rest, ...(saysHasLive ? { hasLive: true } : {}) }
}

export function pageOf(gatewayId: string, page: Page, around: AroundPage): PublishedPage {
  const summary = {
    ...summaryOf(gatewayId, page.summary),
    ...lastSeen(around.lastLive),
  }
  const ready = readyOf(around.here, summary.liveVersion, around.standing)
  const { together: on, anyone, follows, revision: change } = page.live
  return {
    ...summary,
    options: page.options,
    together: {
      on,
      change,
      ...(anyone === undefined ? {} : { anyone }),
      ...(follows === undefined ? {} : { follows }),
    },
    ...(ready ? { ready } : {}),
    ...(page.draft ? { draft: draftOf(gatewayId, page.draft) } : {}),
    ...(around.standing?.hasLive ? { hasLive: true } : {}),
    badge: page.badge,
    address: addressFor(summary.name, around.username),
    ...(page.accessFixed ? { accessFixed: page.accessFixed } : {}),
  }
}

export function releaseOf({
  release,
  artifactVersion,
  note,
  by,
  atMs: at,
  live,
}: WireRelease): PageRelease {
  return {
    releaseId: release,
    ...(artifactVersion === undefined ? {} : { version: artifactVersion }),
    ...(note === undefined ? {} : { what: note }),
    by: by ?? SOMEONE,
    at,
    live,
  }
}

type Clashing = PagesGetStandingResult & {
  readonly live: PageLiveRelease
  readonly newest: number
}

function isClashing(standing: PagesGetStandingResult): standing is Clashing {
  const { live, newest, hasLive, published, merging } = standing
  if (!live || newest === undefined) return false
  return merging !== undefined || (!hasLive && !published)
}

function numberFor(text: string): number {
  let hash = 0x811c9dc5
  for (const letter of text)
    hash = Math.imul(hash ^ (letter.codePointAt(0) ?? 0), 0x01000193) >>> 0
  return hash
}

export function clashingVersion(
  standing: PagesGetStandingResult,
): { readonly change: number; readonly over: number } | undefined {
  if (!isClashing(standing)) return undefined
  const { live, newest, merging } = standing
  return {
    change: numberFor(`${live.release} ${newest} ${merging ?? "apart"}`),
    over: newest,
  }
}

export interface AroundClash {
  readonly here: ArtifactHere | undefined
  readonly lastLive: WireRelease | undefined
  readonly isMerging: boolean
}

function mergeOf(
  { merging, hasLive }: PagesGetStandingResult,
  isMerging: boolean,
): PageClash["merge"] {
  if (merging === undefined || !hasLive) return { kind: "not_started" }
  return { kind: isMerging ? "merging" : "failed" }
}

export function clashOf(
  standing: PagesGetStandingResult,
  { here, lastLive, isMerging }: AroundClash,
): PageClash | null {
  const clashing = clashingVersion(standing)
  if (!clashing || !isClashing(standing) || !here) return null
  const { live, you } = standing
  return {
    change: clashing.change,
    theirs: {
      personId: live.personId ?? live.release,
      by: live.by ?? SOMEONE,
      at: live.atMs ?? lastLive?.lastLiveAtMs ?? here.recordedAtMs,
    },
    yours: { personId: you ?? "you", at: here.recordedAtMs },
    merge: mergeOf(standing, isMerging),
  }
}

export function visitDays(
  days: readonly { readonly day: string; readonly visits: number }[],
  span: VisitSpan,
  now: number,
): readonly VisitDay[] {
  const opens = new Map(days.map((each) => [each.day, each.visits]))
  return Array.from({ length: span }, (_, ago) => {
    const day = new Date(now - ago * dayLasts).toISOString().slice(0, 10)
    return { day, opens: opens.get(day) ?? 0 }
  })
}
