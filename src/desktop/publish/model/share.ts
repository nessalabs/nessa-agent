import { maySend, type HeldChange } from "../../cloud/model/held"
import type { CloudRefusal } from "../../cloud/model/refusal"
import { buildingAwaits, peopleAwait } from "./building"
import type { PageClash } from "./clash"
import type { PageAccess, PublishedPage, PublishOffer, PublishStop } from "./page"
import type { PublishStanding } from "./page"
import type { PageChange } from "./page-change"
import type { PagePerson } from "./people"

export interface ShareRead {
  readonly standing: PublishStanding
  readonly people: readonly PagePerson[] | null
  readonly clash: PageClash | null
}

export type ShareScreen =
  | { readonly kind: "stop"; readonly offer: PublishOffer; readonly stop: PublishStop }
  | { readonly kind: "first"; readonly offer: PublishOffer }
  | { readonly kind: "down"; readonly page: PublishedPage }
  | { readonly kind: "stopped"; readonly page: PublishedPage }
  | { readonly kind: "live"; readonly page: PublishedPage }

export function shareScreen({ standing }: Pick<ShareRead, "standing">): ShareScreen {
  if (standing.kind === "no_page") {
    const { offer, stopped } = standing
    return stopped ? { kind: "stop", offer, stop: stopped } : { kind: "first", offer }
  }
  const { page } = standing
  if (page.state === "stopped") return { kind: "stopped", page }
  if (page.state !== "live") return { kind: "down", page }
  return { kind: "live", page }
}

export type ShareLabel = "publish" | "update" | "share"

export function shareLabel(standing: PublishStanding): ShareLabel {
  if (standing.kind === "no_page" || standing.page.state !== "live") return "publish"
  return standing.page.ready ? "update" : "share"
}

export function openChange<C>(change: HeldChange<C>): C | undefined {
  return maySend(change) ? undefined : change.change
}

export function pageAsPressed(
  page: PublishedPage,
  change: PageChange | undefined,
): PublishedPage {
  switch (change?.kind) {
    case "set_options":
      return { ...page, options: change.options }
    case "set_together":
      return {
        ...page,
        together: {
          ...page.together,
          on: change.on,
          ...(change.anyone ? { anyone: change.anyone } : {}),
        },
      }
    case "let_servers_read":
      return { ...page, serversCanRead: change.on }
    default:
      return page
  }
}

export function peopleAsPressed(
  people: readonly PagePerson[],
  change: PageChange | undefined,
): readonly PagePerson[] {
  return change?.kind === "set_role"
    ? people.map((each) =>
        each.personId === change.personId ? { ...each, role: change.role } : each,
      )
    : people
}

export function firstAccess(offer: PublishOffer): PageAccess {
  return offer.kind === "app" ? "public" : "private"
}

export function accessFixed({
  state,
  accessFixed: why,
}: Pick<PublishedPage, "state" | "accessFixed">): CloudRefusal | undefined {
  if (state === "stopped") return { kind: "page_stopped" }
  return why === undefined ? undefined : { kind: "shared_content_stays" }
}

export type PrivateStep = Extract<
  PageChange,
  { readonly kind: "make_private" | "remove_person" }
>

export type NextToPrivate =
  | { readonly kind: "send"; readonly change: PrivateStep }
  | { readonly kind: "done" }
  | { readonly kind: "cannot"; readonly why: CloudRefusal }

export function nextStepToPrivate(
  page: PublishedPage,
  people: readonly PagePerson[],
  leftOut: readonly string[],
): NextToPrivate {
  const { pageId } = page
  const isPrivate = page.access === "private"
  const why = isPrivate ? undefined : accessFixed(page)
  if (why) return { kind: "cannot", why }
  const person = people.find(
    (each) => each.role !== "owner" && leftOut.includes(each.personId),
  )
  if (person)
    return {
      kind: "send",
      change: {
        kind: "remove_person",
        pageId,
        personId: person.personId,
        overPerson: person.revision,
      },
    }
  return isPrivate
    ? { kind: "done" }
    : { kind: "send", change: { kind: "make_private", pageId, over: page.change } }
}

export interface GoingPrivate {
  readonly pageId: string
  readonly leftOut: readonly string[]
}

export type AfterGoing = NextToPrivate | { readonly kind: "wait" | "stop" }

export function afterGoingPrivate(
  going: GoingPrivate,
  page: PublishedPage,
  people: readonly PagePerson[],
  change: HeldChange<PageChange>["kind"],
): AfterGoing {
  if (change === "refused") return { kind: "stop" }
  if (change !== "none") return { kind: "wait" }
  return nextStepToPrivate(page, people, going.leftOut)
}

export function pageAwaits(
  { standing, people, clash }: ShareRead,
  change: PageChange,
): boolean {
  if (standing.kind !== "page") return true
  return (
    buildingAwaits({ page: standing.page, clash }, change) &&
    (people === null || peopleAwait(people, change))
  )
}
