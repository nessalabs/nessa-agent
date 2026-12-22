export interface LinkClick {
  readonly href: string | null
  readonly page: string
  readonly download: boolean
  readonly handled: boolean
  readonly button: number
  readonly command: boolean
  readonly otherModifier: boolean
}

export type LinkAnswer =
  | { readonly kind: "leave" }
  | { readonly kind: "preview"; readonly url: string }
  | { readonly kind: "keep"; readonly url: string }

const leave: LinkAnswer = { kind: "leave" }

function webLink(click: LinkClick): string | null {
  if (click.href === null || !URL.canParse(click.href)) return null
  const url = new URL(click.href)
  if (url.protocol !== "http:" && url.protocol !== "https:") return null
  return URL.canParse(click.page) && new URL(click.page).origin === url.origin
    ? null
    : url.href
}

export function answerLinkClick(click: LinkClick): LinkAnswer {
  if (click.handled || click.button !== 0 || click.otherModifier || click.download)
    return leave
  const url = webLink(click)
  if (url === null) return leave
  return { kind: click.command ? "keep" : "preview", url }
}
