import { previewPane } from "../../host/window"

const pages = new Set<() => string | null>()

export function followPageKeyboard(livePage: () => string | null): () => void {
  pages.add(livePage)
  return () => void pages.delete(livePage)
}

export function takeKeyboardFromPages(): void {
  for (const livePage of pages) {
    const key = livePage()
    if (key === null) continue
    void previewPane(key, { kind: "yield" }).catch(() => undefined)
    return
  }
}
