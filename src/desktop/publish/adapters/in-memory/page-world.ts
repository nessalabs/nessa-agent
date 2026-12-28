import { sameArtifactRef } from "../../../cloud/model/artifact-ref"
import { CloudRefused, type CloudRefusal } from "../../../cloud/model/refusal"
import type { PageClash } from "../../model/clash"
import type {
  ContentCopy,
  PageAccess,
  PageDraft,
  PageRelease,
  PublishedPage,
  ReadyVersion,
} from "../../model/page"
import type { PageChange } from "../../model/page-change"
import type { PagePerson } from "../../model/people"
import type { VisitDay } from "../../model/visits"

export type HeldDraft = Omit<PageDraft, "hasLive"> & {
  readonly over: string | undefined
}

export interface HeldPage {
  readonly page: Omit<
    PublishedPage,
    | "address"
    | "accessFixed"
    | "badge"
    | "ready"
    | "releaseId"
    | "liveVersion"
    | "publishedAt"
    | "draft"
  > & { readonly draft?: HeldDraft }
  readonly releases: readonly Omit<PageRelease, "live">[]
  readonly liveId: string
  readonly newest: ReadyVersion
  readonly people: readonly PagePerson[]
  readonly clash: PageClash | null
  readonly contents: readonly ContentCopy[]
  readonly visits: readonly VisitDay[]
  readonly refuses: readonly PageChange["kind"][]
}

export interface PageTools {
  readonly you: string
  readonly now: number
  readonly newId: (kind: string) => string
  readonly publicUrl: (name: string) => string
  readonly privateUrl: (name: string) => string
  readonly newAddress: () => Required<Pick<PublishedPage, "url" | "link">>
  readonly linkAt: (url: string) => string
}

export type KeptPageChange = Exclude<PageChange, { kind: "publish" | "delete" }>

export function refuse(refusal: CloudRefusal): never {
  throw new CloudRefused(refusal)
}

export function liveRelease(held: HeldPage): HeldPage["releases"][number] {
  return (
    held.releases.find((each) => each.releaseId === held.liveId) ??
    refuse({ kind: "malformed" })
  )
}

export function readyVersion(held: HeldPage): ReadyVersion | undefined {
  const { version } = liveRelease(held)
  return version === undefined || held.newest.version > version ? held.newest : undefined
}

export function checkMayChange(
  held: HeldPage,
  change: Exclude<PageChange, { kind: "publish" }>,
): void {
  if (held.refuses.includes(change.kind)) refuse({ kind: "not_allowed" })
  if ("over" in change && change.over !== held.page.change)
    refuse({ kind: "changed_since" })
  if ("overClash" in change && change.overClash !== held.clash?.change)
    refuse({ kind: "changed_since" })
  if (change.kind === "merge") checkAccessSeen(held, change.access)
  if ("overTogether" in change && change.overTogether !== held.page.together.change)
    refuse({ kind: "changed_since" })
}

export function checkAccessSeen({ page }: HeldPage, seen: PageAccess): void {
  if (seen !== page.access) refuse({ kind: "changed_since" })
}

function waitsForMerge({ clash }: HeldPage, version: number | undefined): boolean {
  if (clash === null) return false
  return (
    clash.merge.kind !== "merged" ||
    version === undefined ||
    version < clash.merge.version
  )
}

export function hasSharedContent({ page, contents }: HeldPage): boolean {
  return page.kind === "app" && contents.length > 0
}

function withoutLink({ link: _stopped, ...page }: HeldPage["page"]): HeldPage["page"] {
  return page
}

function inOtherMode(held: HeldPage, tools: PageTools): HeldPage {
  if (hasSharedContent(held)) refuse({ kind: "shared_content_stays" })
  const releaseId = tools.newId("release")
  const kept = withDraft(held, undefined)
  return {
    ...kept,
    page: { ...withoutLink(kept.page), state: "live" },
    liveId: releaseId,
    releases: [{ ...liveRelease(held), releaseId, by: tools.you, at: tools.now }],
  }
}

export function changedPage(
  held: HeldPage,
  change: KeptPageChange,
  tools: PageTools,
): HeldPage {
  const next = changed(held, change, tools)
  return "over" in change
    ? { ...next, page: { ...next.page, change: held.page.change + 1 } }
    : next
}

export function mergedPage(held: HeldPage, now: number): HeldPage {
  if (held.clash?.merge.kind !== "merging") return held
  const version = held.newest.version + 1
  return {
    ...held,
    newest: { version, what: "Both changes together", at: now },
    clash: {
      ...held.clash,
      change: held.clash.change + 1,
      merge: { kind: "merged", version },
    },
  }
}

function changed(held: HeldPage, change: KeptPageChange, tools: PageTools): HeldPage {
  const { page, clash } = held
  switch (change.kind) {
    case "update": {
      if (change.version !== held.newest.version) refuse({ kind: "gone" })
      if (page.state === "live" && !readyVersion(held)) refuse({ kind: "not_allowed" })
      if (waitsForMerge(held, change.version)) refuse({ kind: "changed_since" })
      const releaseId = tools.newId("release")
      const { version, what } = held.newest
      const release = { releaseId, version, by: tools.you, at: tools.now }
      return madeLive(held, { ...release, ...(what === undefined ? {} : { what }) })
    }
    case "make_live":
      if (change.fromDraft && change.releaseId !== page.draft?.releaseId)
        refuse({ kind: "changed_since" })
      if (change.releaseId === page.draft?.releaseId && !draftOf(held)?.hasLive)
        refuse({ kind: "changed_since" })
      return change.releaseId === page.draft?.releaseId
        ? madeLive(withDraft(held, undefined), draftRelease(page.draft))
        : madeLive(
            held,
            held.releases.find((each) => each.releaseId === change.releaseId) ??
              refuse({ kind: "gone" }),
          )
    case "make_public": {
      if (page.access === "public") refuse({ kind: "not_allowed" })
      const moved = inOtherMode(held, tools)
      return {
        ...moved,
        page: {
          ...moved.page,
          access: "public",
          url: tools.publicUrl(change.name),
          together: {
            on: page.together.on,
            anyone: "view",
            change: page.together.change + 1,
          },
          serversCanRead: true,
        },
      }
    }
    case "make_link_only": {
      if (page.access === "link") refuse({ kind: "not_allowed" })
      const moved = inOtherMode(held, tools)
      const { on, change: at } = page.together
      return {
        ...moved,
        page: {
          ...moved.page,
          ...tools.newAddress(),
          access: "link",
          options: { ...page.options, searchable: false },
          together: { on, anyone: "view", change: at + 1 },
          serversCanRead: false,
        },
      }
    }
    case "renew_link":
      if (page.access !== "link") refuse({ kind: "not_allowed" })
      return { ...held, page: { ...page, link: tools.linkAt(page.url) } }
    case "make_private": {
      if (page.access === "private") refuse({ kind: "not_allowed" })
      const moved = inOtherMode(held, tools)
      const { on, change: at } = page.together
      return {
        ...moved,
        page: {
          ...moved.page,
          access: "private",
          url: tools.privateUrl(page.name),
          options: { ...page.options, searchable: false },
          together: { on, change: at + 1 },
          serversCanRead: false,
        },
      }
    }
    case "set_options":
      if (change.options.searchable && page.access !== "public")
        refuse({ kind: "not_allowed" })
      if (change.options.copies && page.access === "link") refuse({ kind: "not_allowed" })
      return { ...held, page: { ...page, options: change.options } }
    case "let_servers_read":
      if (page.access !== "private") refuse({ kind: "not_allowed" })
      return { ...held, page: { ...page, serversCanRead: change.on } }
    case "take_down":
      return { ...held, page: { ...page, state: "down" } }
    case "set_together": {
      if (change.anyone && page.access === "private") refuse({ kind: "not_allowed" })
      const anyone = change.anyone ?? page.together.anyone
      return withTogether(held, { on: change.on, ...(anyone ? { anyone } : {}) })
    }
    case "go_back_to_content":
      if (!held.contents.some((each) => each.copyId === change.copyId))
        refuse({ kind: "gone" })
      return withTogether(
        {
          ...held,
          contents: [
            { copyId: tools.newId("copy"), atMs: tools.now, by: tools.you },
            ...held.contents,
          ],
        },
        page.together,
      )
    case "invite":
      if (held.people.some((each) => each.email === change.email))
        refuse({ kind: "already_invited" })
      return {
        ...held,
        people: [
          ...held.people,
          {
            personId: tools.newId("person"),
            name: change.email,
            email: change.email,
            role: change.role,
            state: "invited",
            here: false,
            revision: 1,
          },
        ],
      }
    case "set_role": {
      const person = changeable(held.people, change)
      return withPeople(held, person, [
        { ...person, role: change.role, revision: person.revision + 1 },
      ])
    }
    case "remove_person":
      return withPeople(held, changeable(held.people, change), [])
    case "publish_draft": {
      const own = page.artifact && sameArtifactRef(page.artifact, change.artifact)
      if (!own || change.version !== held.newest.version) refuse({ kind: "gone" })
      if (page.draft?.releaseId !== change.replaces) refuse({ kind: "changed_since" })
      const releaseId = tools.newId("release")
      return withDraft(held, {
        releaseId,
        artifact: change.artifact,
        version: change.version,
        by: tools.you,
        atMs: tools.now,
        url: `https://${releaseId}.nessa.page`,
        over: waitsForMerge(held, change.version) ? undefined : held.liveId,
      })
    }
    case "close_draft":
      if (page.draft?.releaseId !== change.releaseId) refuse({ kind: "gone" })
      return withDraft(held, undefined)
    case "merge":
      if (clash?.merge.kind !== "not_started" && clash?.merge.kind !== "failed")
        return refuse({ kind: "not_allowed" })
      return {
        ...held,
        clash: { ...clash, change: clash.change + 1, merge: { kind: "merging" } },
      }
  }
}

function madeLive(held: HeldPage, release: HeldPage["releases"][number]): HeldPage {
  return {
    ...held,
    page: { ...held.page, state: "live" },
    releases: held.releases.includes(release)
      ? held.releases
      : [release, ...held.releases],
    liveId: release.releaseId,
    clash: release.releaseId === held.liveId ? held.clash : null,
  }
}

export function draftOf({ page, liveId }: HeldPage): PublishedPage["draft"] {
  if (!page.draft) return undefined
  const { over, ...draft } = page.draft
  return { ...draft, hasLive: over === liveId }
}

function draftRelease(draft: HeldDraft): HeldPage["releases"][number] {
  const { releaseId, version, by, atMs: at } = draft
  return { releaseId, by, at, ...(version === undefined ? {} : { version }) }
}

function withDraft(held: HeldPage, draft: HeldDraft | undefined): HeldPage {
  const { draft: _closed, ...page } = held.page
  return { ...held, page: { ...page, ...(draft ? { draft } : {}) } }
}

function withTogether(
  held: HeldPage,
  { on, anyone }: Pick<PublishedPage["together"], "on" | "anyone">,
): HeldPage {
  const change = held.page.together.change + 1
  return {
    ...held,
    page: { ...held.page, together: { on, change, ...(anyone ? { anyone } : {}) } },
  }
}

function withPeople(
  held: HeldPage,
  person: PagePerson,
  instead: readonly PagePerson[],
): HeldPage {
  return {
    ...held,
    people: held.people.flatMap((each) => (each === person ? instead : [each])),
  }
}

function changeable(
  people: readonly PagePerson[],
  { personId, overPerson }: { readonly personId: string; readonly overPerson: number },
): PagePerson {
  const found = people.find((each) => each.personId === personId)
  if (!found) return refuse({ kind: "gone" })
  if (found.role === "owner") refuse({ kind: "not_allowed" })
  if (found.revision !== overPerson) refuse({ kind: "changed_since" })
  return found
}
