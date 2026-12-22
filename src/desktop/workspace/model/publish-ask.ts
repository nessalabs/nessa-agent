export interface PublishAsk {
  readonly artifactId: string
  readonly version: number
  readonly title: string
  readonly kind: "app" | "doc"
  readonly access: "public" | "private"
  readonly together: boolean
  readonly pageId?: string
  readonly url?: string
}

export interface PublishAskWords {
  readonly title: string
  readonly who: string
  readonly publish: string
}

export function publishAskWords(ask: PublishAsk): PublishAskWords {
  const { title, kind, access, together, pageId, version } = ask
  const verb = kind === "app" ? "open" : "read"
  const reach =
    access === "public"
      ? `Anyone with the link can ${verb} it`
      : `Only people you add can ${verb} it`
  const shared = kind === "app" && together ? " and use it together" : ""
  return pageId === undefined
    ? { title: `Publish ${title}?`, who: `${reach}${shared}.`, publish: "Publish" }
    : {
        title: `Update ${title}?`,
        who: `Version ${version} goes live. ${reach}${shared}.`,
        publish: "Update",
      }
}
