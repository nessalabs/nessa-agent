import type { LinkNotOpened } from "../../host"

export interface LinkNotice {
  title: string
  description: string
}

function shorten(url: string): string {
  const limit = 72
  return url.length > limit ? `${url.slice(0, limit - 1)}…` : url
}

export function linkNotice(link: LinkNotOpened): LinkNotice {
  if (link.reason === "refused")
    return {
      title: "Link not opened",
      description: `Nessa opens web and mail links in your browser, and does not open ${shorten(
        link.url,
      )}.`,
    }
  return {
    title: "Browser did not start",
    description: `Nessa could not hand ${shorten(link.url)} to your browser. Opening it there yourself will work.`,
  }
}
