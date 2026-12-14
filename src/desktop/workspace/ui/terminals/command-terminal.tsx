import { Button } from "@nessa-ui/react/button"
import { FocusView } from "@nessa-ui/react/focus-view"
import { useEffect, useRef, useState } from "react"
import { useRaiseFailure, useResolveFailure } from "../../../toasts"
import { DesktopIcon } from "../../../ui/icons"
import type { TerminalFit } from "../../application/ports"
import { terminalOpenFailureNote } from "../../model/terminal"
import { useTerminalSource } from "./terminal-source"
import { TerminalView } from "./terminal-view"
import "./command-terminal.css"

const startFit: TerminalFit = { cols: 100, rows: 28 }

type Shown =
  | { readonly kind: "closed" }
  | { readonly kind: "opening"; readonly round: number }
  | { readonly kind: "open"; readonly round: number; readonly terminalId: string }

function failureDetails(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

export function CommandTerminal({
  command,
  label,
  onClosed,
  ...data
}: {
  command: string
  label: string
  onClosed?: () => void
  [data: `data-${string}`]: string | undefined
}) {
  const source = useTerminalSource()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const [shown, setShown] = useState<Shown>({ kind: "closed" })
  const round = useRef(0)
  const live = useRef<string | undefined>(undefined)
  useEffect(
    () => () => {
      round.current += 1
      const terminalId = live.current
      live.current = undefined
      setShown({ kind: "closed" })
      if (terminalId) void source?.close(terminalId).catch(() => {})
    },
    [source],
  )
  if (!source)
    return (
      <span className="desktop-command-terminal-text" {...data}>
        Run <code>{command}</code> in a terminal
      </span>
    )
  const start = async () => {
    const mine = (round.current += 1)
    setShown({ kind: "opening", round: mine })
    try {
      const entry = await source.open({ kind: "shell" }, crypto.randomUUID(), startFit)
      if (round.current !== mine) {
        void source.close(entry.id).catch(() => {})
        return
      }
      live.current = entry.id
      source.input(entry.id, new TextEncoder().encode(`${command}\r`))
      setShown({ kind: "open", round: mine, terminalId: entry.id })
      resolve(`command-terminal:${command}`)
    } catch (error) {
      if (round.current !== mine) return
      setShown({ kind: "closed" })
      const note = terminalOpenFailureNote(error, { key: `command-terminal:${command}` })
      raise({
        key: note.key,
        title: note.title,
        body: note.body,
        details: failureDetails(error),
      })
    }
  }
  const close = () => {
    round.current += 1
    const terminalId = live.current
    live.current = undefined
    setShown({ kind: "closed" })
    if (terminalId) void source.close(terminalId).catch(() => {})
    onClosed?.()
  }
  return (
    <span className="desktop-command-terminal" {...data}>
      <Button
        variant="tinted"
        size="24"
        shape="pill"
        disabled={shown.kind === "opening"}
        onClick={() => void start()}
        data-command-terminal-start=""
      >
        <DesktopIcon name="terminal" size={12} />
        {label}
      </Button>
      {shown.kind === "open" ? (
        <FocusView
          open
          onOpenChange={(next) => {
            if (!next) close()
          }}
          title={<code className="desktop-command-terminal-title">{command}</code>}
          className="desktop-command-terminal-peek"
          data-command-terminal-peek={shown.terminalId}
          closeLabel="Close terminal"
        >
          <TerminalView terminalId={shown.terminalId} label={command} autoFocus />
        </FocusView>
      ) : null}
    </span>
  )
}
