import type { PageAccess, PageKind } from "../../publish/model/page"

export interface PublishAsk {
  readonly artifactId: string
  readonly version: number
  readonly title: string
  readonly kind: PageKind
  readonly access: PageAccess
  readonly together: boolean
  readonly pageId?: string
  readonly url?: string
}

export interface PublishAskWords {
  readonly act: "Publish" | "Update"
  readonly who: string
}

export function publishAskWords(ask: PublishAsk): PublishAskWords {
  const { kind, access, together, pageId, version } = ask
  const verb = kind === "app" ? "open" : "read"
  const reach =
    access === "public"
      ? `Anyone with the link can ${verb} it`
      : `Only people you add can ${verb} it`
  const shared = kind === "app" && together ? " and use it together" : ""
  return pageId === undefined
    ? { act: "Publish", who: `${reach}${shared}.` }
    : { act: "Update", who: `Version ${version} goes live. ${reach}${shared}.` }
}
