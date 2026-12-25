import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type {
  AnyoneRole,
  PageAccess,
  PageOptions,
  PersonRole,
  PublishRules,
} from "./page"

interface OnPage {
  readonly pageId: string
}

interface OverPage extends OnPage {
  readonly over: number
}

interface OverTogether extends OnPage {
  readonly overTogether: number
}

interface OverPerson extends OnPage {
  readonly personId: string
  readonly overPerson: number
}

export type FirstPublish = {
  readonly kind: "publish"
  readonly artifact: ArtifactRef
  readonly version: number
  readonly to:
    | { readonly access: "public"; readonly name: string }
    | { readonly access: "link" | "private" }
  readonly rules: PublishRules
}

export type OverPageChange =
  | ({ readonly kind: "update"; readonly version: number } & OverPage)
  | ({
      readonly kind: "make_live"
      readonly releaseId: string
      readonly fromDraft?: true
    } & OverPage)
  | ({ readonly kind: "make_public"; readonly name: string } & OverPage)
  | ({ readonly kind: "make_link_only" } & OverPage)
  | ({ readonly kind: "make_private" } & OverPage)
  | ({ readonly kind: "renew_link" } & OverPage)
  | ({ readonly kind: "set_options"; readonly options: PageOptions } & OverPage)
  | ({ readonly kind: "take_down" } & OverPage)
  | ({ readonly kind: "delete" } & OverPage)

export type TogetherChange =
  | ({
      readonly kind: "set_together"
      readonly on: boolean
      readonly anyone?: AnyoneRole
    } & OverTogether)
  | ({ readonly kind: "go_back_to_content"; readonly copyId: string } & OverTogether)

export type PeopleChange =
  | ({
      readonly kind: "invite"
      readonly email: string
      readonly role: PersonRole
    } & OnPage)
  | ({ readonly kind: "set_role"; readonly role: PersonRole } & OverPerson)
  | ({ readonly kind: "remove_person" } & OverPerson)

export type BuildingChange =
  | ({
      readonly kind: "publish_draft"
      readonly artifact: ArtifactRef
      readonly version: number
      readonly replaces?: string
    } & OnPage)
  | ({ readonly kind: "close_draft"; readonly releaseId: string } & OnPage)
  | ({
      readonly kind: "merge"
      readonly overClash: number
      readonly access: PageAccess
    } & OnPage)

export type ServerChange = {
  readonly kind: "let_servers_read"
  readonly on: boolean
  readonly understood: true
} & OnPage

export type PageChange =
  | FirstPublish
  | OverPageChange
  | TogetherChange
  | PeopleChange
  | BuildingChange
  | ServerChange
