import type { PublishAskAccess, PublishAskKind } from "../../../conversation"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { CloudRefusal } from "../../cloud/model/refusal"

export type PageKind = PublishAskKind

export type PageAccess = PublishAskAccess

export type PageState = "unpublished" | "live" | "down" | "stopped"

export type PersonRole = "build" | "edit" | "comment" | "view"

export type AnyoneRole = Exclude<PersonRole, "build">

export interface PageOptions {
  readonly copies: boolean
  readonly searchable: boolean
}

export type PageFollows = "following" | "waiting" | "stopped"

export interface PageTogether {
  readonly on: boolean
  readonly follows?: PageFollows
  readonly anyone?: AnyoneRole
  readonly change: number
}

export interface PageRelease {
  readonly releaseId: string
  readonly version?: number
  readonly what?: string
  readonly by: string
  readonly at: number
  readonly live: boolean
}

export interface PageDraft {
  readonly releaseId: string
  readonly artifact?: ArtifactRef
  readonly version?: number
  readonly by: string
  readonly atMs: number
  readonly url: string
  readonly hasLive: boolean
}

export interface ReadyVersion {
  readonly version: number
  readonly what?: string
  readonly at: number
}

export interface PageSummary {
  readonly pageId: string
  readonly artifact?: ArtifactRef
  readonly name: string
  readonly kind: PageKind
  readonly url: string
  readonly link?: string
  readonly state: PageState
  readonly access: PageAccess
  readonly releaseId?: string
  readonly liveVersion?: number
  readonly publishedAt?: number
  readonly change: number
  readonly yourRole: PersonRole | "owner"
}

export interface PublishedPage extends PageSummary {
  readonly options: PageOptions
  readonly together: PageTogether
  readonly ready?: ReadyVersion
  readonly draft?: PageDraft
  readonly hasLive?: boolean
  readonly badge: boolean
  readonly address: AddressOffer
  readonly accessFixed?: "shared_content"
}

export interface AddressOffer {
  readonly suggested: string
  readonly ending: string
  readonly longest: number
}

export interface PageLink {
  readonly pageId: string
  readonly url?: string
}

export type PublishedArtifacts = ReadonlyMap<string, PageLink>

export interface PublishOffer {
  readonly artifact: ArtifactRef
  readonly name: string
  readonly kind: PageKind
  readonly version: number
  readonly address: AddressOffer
  readonly rules: PublishRules
}

export interface PublishRules {
  readonly options: PageOptions
  readonly together: boolean
  readonly anyone: AnyoneRole
}

export type PublishStop = Extract<
  CloudRefusal,
  { readonly kind: "signed_out" | "paused" | "limit_reached" | "username_needed" }
>

export type PublishStanding =
  | {
      readonly kind: "no_page"
      readonly offer: PublishOffer
      readonly stopped?: PublishStop
    }
  | { readonly kind: "page"; readonly page: PublishedPage }

export interface PublishedPages {
  readonly pages: readonly PageSummary[]
  readonly next?: string
}

export interface PageReleases {
  readonly releases: readonly PageRelease[]
  readonly next?: string
}

export interface ContentCopy {
  readonly copyId: string
  readonly atMs: number
  readonly by?: string
}

export interface ContentCopies {
  readonly copies: readonly ContentCopy[]
  readonly next?: string
}

export function linkToSend({
  access,
  url,
  link,
}: Pick<PageSummary, "access" | "url" | "link">): string | undefined {
  return access === "link" ? link : url
}

export function pageLink(page: PageSummary): PageLink {
  const url = linkToSend(page)
  return { pageId: page.pageId, ...(url === undefined ? {} : { url }) }
}

export type NameFault = "empty" | "too_long" | "characters"

const nameShape = /^[a-z0-9]+(?:-[a-z0-9]+)*$/

export function nameFault(name: string, longest: number): NameFault | undefined {
  if (name === "") return "empty"
  if (name.length > longest) return "too_long"
  return nameShape.test(name) ? undefined : "characters"
}

export function tidyAddressName(typed: string): string {
  return typed.toLowerCase().replace(/[^a-z0-9]+/g, "-")
}

export function keepsUp({
  kind,
  state,
  together: { on, follows },
}: Pick<PublishedPage, "kind" | "state" | "together">): "following" | "waiting" | null {
  if (kind !== "doc" || state !== "live" || !on) return null
  return follows === "following" || follows === "waiting" ? follows : null
}

export function withReady(
  { ready: _before, ...page }: PublishedPage,
  ready: ReadyVersion | undefined,
): PublishedPage {
  return { ...page, ...(ready ? { ready } : {}) }
}
