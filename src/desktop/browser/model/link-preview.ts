export interface ClickPoint {
  readonly x: number
  readonly y: number
}

export interface LinkPreview {
  readonly id: string
  readonly asked: string
  readonly url: string
  readonly title: string | null
  readonly private: boolean
  readonly sessionId: string | null
  readonly from: ClickPoint | null
}

export type LinkPreviewEvent =
  | {
      readonly kind: "opened"
      readonly id: string
      readonly url: string
      readonly private?: boolean
      readonly sessionId?: string | null
      readonly from?: ClickPoint | null
    }
  | {
      readonly kind: "moved"
      readonly id: string
      readonly url: string
      readonly title: string | null
    }
  | { readonly kind: "closed"; readonly id: string }

export function stepPreview(
  preview: LinkPreview | null,
  event: LinkPreviewEvent,
): LinkPreview | null {
  if (event.kind === "opened")
    return {
      id: event.id,
      asked: event.url,
      url: event.url,
      title: null,
      private: event.private === true,
      sessionId: event.sessionId ?? null,
      from: event.from ?? null,
    }
  if (preview === null || preview.id !== event.id) return preview
  if (event.kind === "closed") return null
  if (preview.url === event.url && preview.title === event.title) return preview
  return { ...preview, url: event.url, title: event.title }
}

export interface KeptPage {
  readonly url: string
  readonly private: boolean
  readonly live: boolean
}

export function keptPage(preview: LinkPreview, forwarded: boolean): KeptPage {
  const moved =
    forwarded &&
    URL.canParse(preview.url) &&
    new URL(preview.url).hostname === "127.0.0.1"
  return {
    url: moved ? preview.asked : preview.url,
    private: preview.private,
    live: !moved,
  }
}
