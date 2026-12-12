import { createContext, useContext, useEffect, useState, type ReactNode } from "react"
import type { Toasts } from "../application/toasts"
import type { Failure } from "../model/toasts"
import { ToastStack } from "./toast-stack"

const ToastsContext = createContext<Toasts | undefined>(undefined)

export function ToastsProvider({
  toasts,
  children,
}: {
  toasts: Toasts | undefined
  children: ReactNode
}) {
  return <ToastsContext.Provider value={toasts}>{children}</ToastsContext.Provider>
}

const ignore = () => {}

export function useRaiseFailure(): (failure: Failure) => void {
  return useContext(ToastsContext)?.raise ?? ignore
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
  const expanded = state?.holds.includes("hover") ?? false
  useEffect(() => {
    if (shown.length === 0 && expanded) toasts?.release("hover")
  }, [shown.length, expanded, toasts])
  if (!toasts || shown.length === 0) return null
  return (
    <ToastStack
      toasts={shown}
      expanded={expanded}
      onExpanded={(next) => (next ? toasts.hold("hover") : toasts.release("hover"))}
      onDismiss={(id) => toasts.close(id)}
    />
  )
}
