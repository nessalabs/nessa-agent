import type {
  TerminalFit,
  TerminalProtocolMessage,
  TerminalSource,
  TerminalView,
} from "../../application/ports"
import type { TerminalEntry } from "../../model/terminal"

const prompt = "~/nessa % "

interface Screen {
  readonly lines: readonly string[]
  readonly typed: string
  readonly ended: boolean
}

export function inMemoryTerminals({ now }: { now: () => number }): TerminalSource {
  let terminals: readonly TerminalEntry[] = []
  const made = new Map<string, TerminalEntry>()
  const followers = new Set<(list: readonly TerminalEntry[]) => void>()
  const screens = new Map<string, Screen>()
  const decoders = new Map<string, TextDecoder>()
  let opened = 0
  const painters = new Map<string, Set<() => void>>()
  const publish = (next: readonly TerminalEntry[]) => {
    terminals = next
    for (const follower of followers) follower(terminals)
  }
  const repaint = (terminalId: string) => {
    for (const paint of painters.get(terminalId) ?? []) paint()
  }
  const type = (terminalId: string, bytes: Uint8Array) => {
    const screen = screens.get(terminalId)
    const decoder = decoders.get(terminalId)
    if (!screen || !decoder || screen.ended) return
    let { lines, typed } = screen
    for (const char of decoder.decode(bytes, { stream: true })) {
      if (char === "\r") {
        lines = [...lines, `${prompt}${typed}`]
        typed = ""
      } else if (char === "\x7f") typed = typed.slice(0, -1)
      else if (char >= " ") typed += char
    }
    screens.set(terminalId, { lines, typed, ended: false })
    repaint(terminalId)
  }
  return {
    follow(onList) {
      followers.add(onList)
      onList(terminals)
      return () => void followers.delete(onList)
    },
    open(request, requestId) {
      const held = made.get(requestId)
      if (held) return Promise.resolve(held)
      const n = (opened += 1)
      const run = request.kind === "run"
      const entry: TerminalEntry = {
        id: `t_${n.toString(16).padStart(32, "0")}`,
        title: request.kind === "run" ? (request.command.split("\n")[0] ?? "") : "zsh",
        kind: request.kind,
        channelId: request.kind === "shell" ? (request.channelId ?? "") : "",
        ...(request.kind === "run" ? { conversationId: request.conversationId } : {}),
        requestId,
        folder: "~/nessa",
        shell: "/bin/zsh",
        runsOn: "here",
        startedAtMs: now(),
        ...(run
          ? { state: "exited", exitStatus: 0, endedAtMs: now() }
          : { state: "running" }),
      }
      made.set(requestId, entry)
      screens.set(entry.id, {
        lines: run
          ? request.command
              .split("\n")
              .map((line, at) => (at === 0 ? `${prompt}${line}` : line))
          : [],
        typed: "",
        ended: run,
      })
      decoders.set(entry.id, new TextDecoder())
      publish([...terminals, entry])
      return Promise.resolve(entry)
    },
    view(terminalId) {
      return sampleView({
        screen: () => screens.get(terminalId),
        watch: (paint) => {
          if (!screens.has(terminalId)) return
          const held = painters.get(terminalId) ?? new Set<() => void>()
          painters.set(terminalId, held)
          held.add(paint)
        },
        unwatch: (paint) => void painters.get(terminalId)?.delete(paint),
        type: (bytes) => type(terminalId, bytes),
      })
    },
    input: type,
    close(terminalId) {
      screens.delete(terminalId)
      decoders.delete(terminalId)
      painters.delete(terminalId)
      for (const [requestId, entry] of made)
        if (entry.id === terminalId) made.delete(requestId)
      publish(terminals.filter((each) => each.id !== terminalId))
      return Promise.resolve()
    },
    rename(terminalId, title) {
      for (const [requestId, entry] of made)
        if (entry.id === terminalId) made.set(requestId, { ...entry, title })
      publish(
        terminals.map((each) => (each.id === terminalId ? { ...each, title } : each)),
      )
      return Promise.resolve()
    },
  }
}

function sampleView({
  screen,
  watch,
  unwatch,
  type,
}: {
  screen: () => Screen | undefined
  watch: (paint: () => void) => void
  unwatch: (paint: () => void) => void
  type: (bytes: Uint8Array) => void
}): TerminalView {
  const listeners = new Set<(message: TerminalProtocolMessage) => void>()
  let size: TerminalFit | null = null
  const emit = (message: TerminalProtocolMessage) => {
    for (const listener of listeners) listener(message)
  }
  const row = (text: string, cols: number) => {
    const glyphs = Array.from(text)
    return Array.from(
      { length: cols },
      (_, index) => [glyphs[index] ?? "", 1, 0] as const,
    )
  }
  const paint = () => {
    const held = screen()
    if (!size || !held) return
    const all = held.ended ? held.lines : [...held.lines, `${prompt}${held.typed}`]
    const shown = all.slice(-size.rows)
    const last = shown.at(-1) ?? ""
    const { cols, rows } = size
    emit({
      type: "frame",
      cursor: {
        col: Math.min(Array.from(last).length, cols - 1),
        row: Math.max(shown.length - 1, 0),
        visible: !held.ended,
      },
      rows: Array.from({ length: rows }, (_, y) => ({
        y,
        cells: row(shown[y] ?? "", cols),
      })),
      total: shown.length,
    })
  }
  const attach = (fit: TerminalFit) => {
    const first = size === null
    size = fit
    emit({ type: "ready", cols: fit.cols, rows: fit.rows })
    if (first) {
      emit({ type: "styles", styles: [] })
      emit({
        type: "modes",
        application_cursor: false,
        bracketed_paste: false,
        alternate_screen: false,
        mouse: "none",
        mouse_encoding: "sgr",
      })
      watch(paint)
    }
    paint()
  }
  return {
    subscribe(listener) {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    fit: attach,
    focus: attach,
    input: type,
    history() {},
    release() {
      unwatch(paint)
      listeners.clear()
    },
  }
}
