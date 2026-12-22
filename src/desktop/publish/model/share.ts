import type { HeldChange } from "../../cloud/model/held"
import type { PageClash } from "./clash"
import type { PageAccess, PublishedPage, PublishOffer, PublishStop } from "./page"
import type { PublishStanding } from "./page"
import type { PageChange } from "./page-change"
import type { PagePerson } from "./people"

export interface ShareRead {
  readonly standing: PublishStanding
  readonly people: readonly PagePerson[]
  readonly clash: PageClash | null
}

export type ShareScreen =
  | { readonly kind: "stop"; readonly offer: PublishOffer; readonly stop: PublishStop }
  | { readonly kind: "first"; readonly offer: PublishOffer }
  | { readonly kind: "clash"; readonly page: PublishedPage }
  | { readonly kind: "down"; readonly page: PublishedPage }
  | { readonly kind: "stopped"; readonly page: PublishedPage }
  | { readonly kind: "live"; readonly page: PublishedPage }

export function shareScreen({ standing, clash }: ShareRead): ShareScreen {
  if (standing.kind === "no_page") {
    const { offer, stopped } = standing
    return stopped ? { kind: "stop", offer, stop: stopped } : { kind: "first", offer }
  }
  const { page } = standing
  if (page.state === "stopped") return { kind: "stopped", page }
  if (page.state !== "live") return { kind: "down", page }
  return clash ? { kind: "clash", page } : { kind: "live", page }
}

export type ShareLabel = "publish" | "update" | "share"

export function shareLabel(standing: PublishStanding): ShareLabel {
  if (standing.kind === "no_page" || standing.page.state !== "live") return "publish"
  return standing.page.ready ? "update" : "share"
}

export function openChange<C>(change: HeldChange<C>): C | undefined {
  return change.kind === "none" || change.kind === "refused" ? undefined : change.change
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

export type PrivateStep = Extract<
  PageChange,
  { readonly kind: "make_private" | "remove_person" }
>

export function nextStepToPrivate(
  page: PublishedPage,
  people: readonly PagePerson[],
  leftOut: readonly string[],
): PrivateStep | undefined {
  const { pageId } = page
  if (page.access === "private") return undefined
  const person = people.find(
    (each) => each.role !== "owner" && leftOut.includes(each.personId),
  )
  return person
    ? {
        kind: "remove_person",
        pageId,
        personId: person.personId,
        overPerson: person.change,
      }
    : { kind: "make_private", pageId, over: page.change }
}

export interface GoingPrivate {
  readonly leftOut: readonly string[]
}

export type AfterGoing =
  | { readonly kind: "wait" }
  | { readonly kind: "send"; readonly change: PrivateStep }
  | { readonly kind: "stop" }

export function afterGoingPrivate(
  going: GoingPrivate,
  page: PublishedPage,
  people: readonly PagePerson[],
  change: HeldChange<PageChange>["kind"],
): AfterGoing {
  if (change === "refused") return { kind: "stop" }
  if (change !== "none") return { kind: "wait" }
  const next = nextStepToPrivate(page, people, going.leftOut)
  return next ? { kind: "send", change: next } : { kind: "stop" }
}
