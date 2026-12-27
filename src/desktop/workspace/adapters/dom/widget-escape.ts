import { createContext, useContext, useEffect, useMemo, type RefObject } from "react"
import type { DesktopStore } from "../../../store"
import { escapeStack, type EscapeStack } from "../../../widgets"
import { inModal } from "../../../adapters/modal"
import { showContent } from "../store/commands"
import { selectWindowWidget } from "../store/selectors"

interface EscapeHost {
  readonly stack: EscapeStack
  readonly element: RefObject<HTMLElement | null>
}

export type EscapeScopes = Map<string, EscapeHost>

const EscapeScopesContext = createContext<EscapeScopes | null>(null)
export const EscapeScopesProvider = EscapeScopesContext.Provider

export const windowScope = "window"

export const panelScope = "panel"

export function useEscapeScope(
  scope: string,
  element: RefObject<HTMLElement | null>,
): EscapeStack {
  const scopes = useContext(EscapeScopesContext)
  const stack = useMemo(() => escapeStack(), [])
  useEffect(() => {
    if (!scopes) return
    const host = { stack, element }
    scopes.set(scope, host)
    return () => {
      if (scopes.get(scope) === host) scopes.delete(scope)
    }
  }, [scopes, scope, stack, element])
  return stack
}

export function useWidgetEscape({
  store,
  root,
  scopes,
}: {
  store: DesktopStore
  root: RefObject<HTMLElement | null>
  scopes: EscapeScopes
}): void {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return
      const scope = root.current
      if (!scope || scope.closest("[inert]") || inModal(event.target)) return
      if (selectWindowWidget(store.getState())) {
        event.preventDefault()
        if (!scopes.get(windowScope)?.stack.escape())
          store.dispatch(showContent({ content: "panes" }))
        return
      }
      const active = document.activeElement
      if (!active) return
      for (const [name, host] of scopes) {
        if (name === windowScope || !host.element.current?.contains(active)) continue
        if (host.stack.escape()) event.preventDefault()
        return
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [store, root, scopes])
}
