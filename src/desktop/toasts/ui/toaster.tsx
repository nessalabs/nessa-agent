import { createContext, useContext, useEffect, useState, type ReactNode } from "react"
import type { Toasts } from "../application/toasts"
import type { Failure } from "../model/toasts"
import { ClearPlaces, ClearPlacesContext } from "../../ui/clear-places"
import { ToastStack } from "./toast-stack"

const ToastsContext = createContext<Toasts | undefined>(undefined)

export function ToastsProvider({
  toasts,
  children,
}: {
  toasts: Toasts | undefined
  children: ReactNode
}) {
  const [places] = useState(() => new ClearPlaces())
  return (
    <ToastsContext.Provider value={toasts}>
      <ClearPlacesContext.Provider value={places}>{children}</ClearPlacesContext.Provider>
    </ToastsContext.Provider>
  )
}

const ignore = () => {}

export function useRaiseFailure(): (failure: Failure) => void {
  return useContext(ToastsContext)?.raise ?? ignore
}

export function useResolveFailure(): (key: string) => void {
  return useContext(ToastsContext)?.resolve ?? ignore
}

export function Toaster() {
  const toasts = useContext(ToastsContext)
  const [state, setState] = useState(() => toasts?.state())
  useEffect(() => {
    if (!toasts) return
    setState(toasts.state())
    return toasts.subscribe(setState)
  }, [toasts])
  useEffect(() => {
    if (!toasts) return
    const follow = () =>
      document.visibilityState === "hidden"
        ? toasts.hold("hidden")
        : toasts.release("hidden")
    follow()
    document.addEventListener("visibilitychange", follow)
    return () => {
      document.removeEventListener("visibilitychange", follow)
      toasts.release("hidden")
    }
  }, [toasts])
  const shown = state?.toasts ?? []
  const holds = state?.holds ?? []
  const expanded = holds.includes("pointer") || holds.includes("focus")
  const ids = shown.map((toast) => toast.id).join(" ")
  useEffect(() => {
    if (!toasts) return
    const now = toasts.state()
    if (now.toasts.length === 0) toasts.release("pointer")
    const focused = document.activeElement
    if (
      now.holds.includes("focus") &&
      (!focused?.closest("[data-toasts]") || focused.closest("[inert]"))
    )
      toasts.release("focus")
  }, [ids, toasts])
  if (!toasts || shown.length === 0) return null
  return (
    <ToastStack
      toasts={shown}
      expanded={expanded}
      onPointer={(over) => (over ? toasts.hold("pointer") : toasts.release("pointer"))}
      onFocusWithin={(within) =>
        within ? toasts.hold("focus") : toasts.release("focus")
      }
      onDismiss={(id) => toasts.close(id)}
    />
  )
}
