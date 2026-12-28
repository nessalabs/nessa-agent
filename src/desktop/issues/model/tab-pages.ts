export type TabPicture = { url: string; image: string }
export type TabPage = { url: string; audible: boolean; picture?: TabPicture }
export type TabPages = ReadonlyMap<string, TabPage>

export type TabPageEvent =
  | { kind: "moved"; tab: string; url: string; audible: boolean }
  | { kind: "pictured"; tab: string; picture: TabPicture }
  | { kind: "gone"; tab: string }

export function placesPlaying(
  open: readonly { readonly place: string; readonly tab: { readonly id: string } }[],
  pages: TabPages,
): ReadonlySet<string> {
  return new Set(
    open.flatMap(({ place, tab }) => (pages.get(tab.id)?.audible ? [place] : [])),
  )
}

export function stepTabPages(pages: TabPages, event: TabPageEvent): TabPages {
  const before = pages.get(event.tab)
  switch (event.kind) {
    case "gone": {
      if (!before) return pages
      const next = new Map(pages)
      next.delete(event.tab)
      return next
    }
    case "moved": {
      const picture = before?.picture?.url === event.url ? before.picture : undefined
      if (
        before &&
        before.url === event.url &&
        before.audible === event.audible &&
        before.picture === picture
      )
        return pages
      return new Map(pages).set(event.tab, {
        url: event.url,
        audible: event.audible,
        picture,
      })
    }
    case "pictured": {
      if (!before || before.url !== event.picture.url) return pages
      return new Map(pages).set(event.tab, { ...before, picture: event.picture })
    }
  }
}
