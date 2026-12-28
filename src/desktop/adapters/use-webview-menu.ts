import { useEffect } from "react"
import { webviewMenuOpens } from "../model/webview-menu"

const textInputTypes: ReadonlySet<string> = new Set([
  "",
  "text",
  "search",
  "url",
  "email",
  "password",
  "tel",
  "number",
])

function inEditableText(target: Element): boolean {
  const field = target.closest("input, textarea, [contenteditable]")
  if (field instanceof HTMLTextAreaElement) return true
  if (field instanceof HTMLInputElement)
    return textInputTypes.has(field.getAttribute("type") ?? "")
  return field !== null && field.getAttribute("contenteditable") !== "false"
}

function onSelectedText(x: number, y: number): boolean {
  const selection = document.getSelection()
  if (!selection || selection.isCollapsed) return false
  for (let index = 0; index < selection.rangeCount; index += 1) {
    for (const rect of selection.getRangeAt(index).getClientRects()) {
      if (x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom)
        return true
    }
  }
  return false
}

export function useWebviewMenu({ inspectable }: { inspectable: boolean }): void {
  useEffect(() => {
    const onContextMenu = (event: MouseEvent) => {
      if (event.defaultPrevented || !(event.target instanceof Element)) return
      const opens = webviewMenuOpens(
        {
          inEditableText: inEditableText(event.target),
          onSelectedText: onSelectedText(event.clientX, event.clientY),
          withOption: event.altKey,
        },
        inspectable,
      )
      if (!opens) event.preventDefault()
    }
    window.addEventListener("contextmenu", onContextMenu)
    return () => window.removeEventListener("contextmenu", onContextMenu)
  }, [inspectable])
}
