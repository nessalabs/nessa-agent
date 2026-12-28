export type WidgetState =
  | { readonly kind: "ready"; readonly title: string; readonly origin?: string }
  | { readonly kind: "unread" }
  | { readonly kind: "missing" }
  | { readonly kind: "off" }
  | { readonly kind: "unshowable" }

export type WidgetAnswer =
  | { readonly registered: false }
  | { readonly registered: true; readonly name: string; readonly state: WidgetState }

export type WidgetPlace = "inline" | "panel" | "window"

export type OpenPlace = Exclude<WidgetPlace, "inline">

export interface OfferedPlaces {
  readonly inline: boolean
  readonly window: boolean
}

export interface HostContext {
  readonly theme: "light" | "dark"
  readonly locale: string
  readonly size: { readonly width: number; readonly height: number } | null
  readonly safeArea: {
    readonly top: number
    readonly right: number
    readonly bottom: number
    readonly left: number
  }
}
