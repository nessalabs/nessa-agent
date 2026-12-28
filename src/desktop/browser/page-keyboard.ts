import { previewPane } from "../../host/window"

export interface PageKeyboard {
  follow(livePage: () => string | null): () => void
  takeFromPages(): void
}

export function createPageKeyboard(): PageKeyboard {
  const pages = new Set<() => string | null>()

  return {
    follow(livePage: () => string | null): () => void {
      pages.add(livePage)
      return () => void pages.delete(livePage)
    },
    takeFromPages(): void {
      for (const livePage of pages) {
        const key = livePage()
        if (key === null) continue
        void previewPane(key, { kind: "yield" }).catch(() => undefined)
        return
      }
    },
  }
}
