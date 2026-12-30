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
  readonly takenDown?: boolean
  readonly note?: string
}

export interface PublishAskWords {
  readonly act: "Publish" | "Update"
  readonly who: string
}

const whoCan: Readonly<Record<PageAccess, string>> = {
  public: "Anyone",
  link: "Anyone with the link",
  private: "Only people you add",
}

export function publishAskWords(ask: PublishAsk): PublishAskWords {
  const { kind, access, together, pageId, version, takenDown } = ask
  const verb = kind === "app" ? "open" : "read"
  const reach = `${whoCan[access]} can ${verb} it`
  const shared = kind === "app" && together ? " and use it together" : ""
  const later =
    kind === "doc" && together ? " They see later changes as they’re made." : ""
  if (pageId === undefined) return { act: "Publish", who: `${reach}${shared}.${later}` }
  const what = takenDown
    ? `The page is down now. Version ${version} puts it back up.`
    : `Version ${version} goes live.`
  return { act: "Update", who: `${what} ${reach}${shared}.${later}` }
}
