import { memo, useEffect, useMemo, useRef, useState, type ComponentProps } from "react"
import type { TerminalFit, TerminalView as SourceView } from "../../application/ports"
import { Terminal, type TerminalMessage } from "@nessa-ui/react/terminal"
import { useTerminalSource } from "./terminal-source"

export const TerminalView = memo(function TerminalView({
  terminalId,
  label,
  autoFocus,
  className,
  onCopyText,
  scrollsHistory,
  ownsSize = false,
}: {
  terminalId: string
  label: string
  autoFocus?: boolean
  className?: string
  onCopyText?: ComponentProps<typeof Terminal>["onCopyText"]
  scrollsHistory?: ComponentProps<typeof Terminal>["scrollsHistory"]
  ownsSize?: boolean
}) {
  const source = useTerminalSource()
  const [held, setHeld] = useState<{ terminalId: string; view: SourceView } | null>(null)
  useEffect(() => {
    if (!source) return
    const made = { terminalId, view: source.view(terminalId) }
    setHeld(made)
    return () => {
      made.view.release()
      setHeld((current) => (current === made ? null : current))
    }
  }, [source, terminalId])
  const view = held?.terminalId === terminalId ? held.view : null
  const subscribe = useMemo(
    () => (listener: (message: TerminalMessage) => void) =>
      view
        ? view.subscribe((message) => listener(message as unknown as TerminalMessage))
        : () => {},
    [view],
  )
  const lastFit = useRef<{ view: SourceView; fit: TerminalFit } | null>(null)
  const pendingClaim = useRef<SourceView | null>(null)
  const sizing = useMemo(
    () =>
      view
        ? {
            fit: (fit: TerminalFit) => {
              lastFit.current = { view, fit }
              if (pendingClaim.current === view) {
                pendingClaim.current = null
                view.focus(fit)
              } else view.fit(fit)
            },
            focus: (fit: TerminalFit) => {
              lastFit.current = { view, fit }
              pendingClaim.current = null
              view.focus(fit)
            },
          }
        : null,
    [view],
  )
  useEffect(() => {
    pendingClaim.current = null
    if (!ownsSize || !view) return
    const last = lastFit.current
    if (last?.view === view) view.focus(last.fit)
    else pendingClaim.current = view
  }, [ownsSize, view])
  if (!view || !sizing) return null
  return (
    <Terminal
      key={terminalId}
      aria-label={label}
      className={className}
      autoFocus={autoFocus}
      subscribe={subscribe}
      onInput={view.input}
      onFit={sizing.fit}
      onFocusView={sizing.focus}
      onHistory={view.history}
      onCopyText={onCopyText}
      scrollsHistory={scrollsHistory}
    />
  )
})
