import { useEffect, type RefObject } from "react"
import { hasNativeHost } from "../../../../host"
import { isMac } from "../../../adapters/platform"
import { commandKey, commandLabel } from "../../../model/keyboard"
import { openInBrowser } from "../../../settings/adapters/boat-gateway"

const openable = ["http:", "https:", "mailto:"]

function address(link: HTMLAnchorElement): string | undefined {
  try {
    return openable.includes(new URL(link.href).protocol) ? link.href : undefined
  } catch {
    return undefined
  }
}

/**
 * Links in an artifact open in the person's browser: a click while reading,
 * a command-click while editing, where a plain click places the caret.
 */
export function useArtifactLinks(
  surface: RefObject<HTMLElement | null>,
  editing: boolean,
): void {
  useEffect(() => {
    const root = surface.current
    if (!root) return
    const open = openInBrowser(hasNativeHost())
    const hint = `${commandLabel(isMac)}Click to open`
    const linkAt = (target: EventTarget | null) =>
      target instanceof Element
        ? target.closest<HTMLAnchorElement>(".nessa-document-content a[href]")
        : null
    const held = (down: boolean) =>
      root.toggleAttribute("data-link-command", editing && down)
    const click = (event: MouseEvent) => {
      const link = linkAt(event.target)
      if (!link || event.button !== 0) return
      const url = address(link)
      if (editing && !commandKey(event, isMac)) return
      event.preventDefault()
      event.stopPropagation()
      if (url) open(url)
    }
    const over = (event: PointerEvent) => {
      const link = linkAt(event.target)
      if (!link) return
      const url = address(link) ?? link.getAttribute("href") ?? ""
      link.title = editing ? `${url}\n${hint}` : url
      held(commandKey(event, isMac))
    }
    const key = (event: KeyboardEvent) => held(commandKey(event, isMac))
    const release = () => held(false)
    const view = root.ownerDocument.defaultView
    root.addEventListener("click", click, true)
    root.addEventListener("pointerover", over)
    view?.addEventListener("keydown", key)
    view?.addEventListener("keyup", key)
    view?.addEventListener("blur", release)
    return () => {
      root.removeEventListener("click", click, true)
      root.removeEventListener("pointerover", over)
      view?.removeEventListener("keydown", key)
      view?.removeEventListener("keyup", key)
      view?.removeEventListener("blur", release)
      root.removeAttribute("data-link-command")
    }
  }, [surface, editing])
}
