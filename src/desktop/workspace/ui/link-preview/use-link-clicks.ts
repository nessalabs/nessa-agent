import { useEffect, type RefObject } from "react"
import { hasNativeHost } from "../../../../host/window"
import { isMac } from "../../../adapters/platform"
import { answerLinkClick } from "../../../browser/model/link-click"
import { projectMockOn } from "../../../model/project-mock"
import { previewLink, type LinkLanding } from "../../adapters/store/link-commands"
import { rememberOrigin } from "../../adapters/dom/link-origin"
import { useWorkspaceStore } from "../../adapters/store/hooks"
import { selectFocusedSessionId } from "../../adapters/store/selectors"

export const pagesOpenHere = () => hasNativeHost() || projectMockOn

export function useLinkClicks(
  root: RefObject<HTMLElement | null>,
  landing: LinkLanding,
): void {
  const store = useWorkspaceStore()
  useEffect(() => {
    if (!pagesOpenHere()) return
    const onClick = (event: MouseEvent) => {
      const { target } = event
      if (!(target instanceof Element) || !root.current?.contains(target)) return
      const link = target.closest<HTMLAnchorElement>("a[href]")
      if (!link) return
      const command = isMac ? event.metaKey : event.ctrlKey
      const answer = answerLinkClick({
        href: link.href,
        page: window.location.href,
        download: link.hasAttribute("download"),
        handled: event.defaultPrevented,
        button: event.button,
        command,
        otherModifier:
          event.shiftKey || event.altKey || (isMac ? event.ctrlKey : event.metaKey),
      })
      if (answer.kind === "leave") return
      event.preventDefault()
      if (answer.kind === "keep" && landing.offered(store.getState()))
        store.dispatch(
          landing.open({
            url: answer.url,
            private: false,
            sessionId: selectFocusedSessionId(store.getState()),
          }),
        )
      else
        rememberOrigin(store.dispatch(previewLink({ url: answer.url })), link, {
          x: event.clientX,
          y: event.clientY,
        })
    }
    document.addEventListener("click", onClick)
    return () => document.removeEventListener("click", onClick)
  }, [landing, root, store])
}
