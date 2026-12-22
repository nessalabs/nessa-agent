export interface ClickPoint {
  readonly x: number
  readonly y: number
}

export interface LinkPreview {
  readonly id: string
  readonly asked: string
  readonly url: string
  readonly cloud: string | null
  readonly ported: boolean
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
      readonly cloud?: string | null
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
      cloud: null,
      ported: false,
      title: null,
      private: event.private === true,
      sessionId: event.sessionId ?? null,
      from: event.from ?? null,
    }
  if (preview === null || preview.id !== event.id) return preview
  if (event.kind === "closed") return null
  const { url, title, cloud = null } = event
  if (preview.url === url && preview.title === title && preview.cloud === cloud)
    return preview
  return { ...preview, url, title, cloud, ported: preview.ported || cloud !== null }
}

export interface KeptPage {
  readonly url: string
  readonly private: boolean
  readonly live: boolean
}

export function keptPage({ url, cloud, ported, private: priv }: LinkPreview): KeptPage {
  return { url: cloud ?? url, private: priv, live: !ported }
}
