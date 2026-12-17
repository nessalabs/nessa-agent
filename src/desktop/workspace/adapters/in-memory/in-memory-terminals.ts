import type {
  TerminalFit,
  TerminalProtocolMessage,
  TerminalSource,
  TerminalView,
} from "../../application/ports"
import type { TerminalEntry } from "../../model/terminal"

const prompt = "~/nessa % "

export function inMemoryTerminals({ now }: { now: () => number }): TerminalSource {
  let terminals: readonly TerminalEntry[] = []
  const made = new Map<string, TerminalEntry>()
  const followers = new Set<(list: readonly TerminalEntry[]) => void>()
  const screens = new Map<string, { lines: readonly string[]; typed: string }>()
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
    if (!screen) return
    let { lines, typed } = screen
    for (const char of new TextDecoder().decode(bytes)) {
      if (char === "\r") {
        lines = [...lines, `${prompt}${typed}`]
        typed = ""
      } else if (char === "\x7f") typed = typed.slice(0, -1)
      else if (char >= " ") typed += char
    }
    screens.set(terminalId, { lines, typed })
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
      const n = made.size + 1
      const entry: TerminalEntry = {
        id: `t_${n.toString(16).padStart(32, "0")}`,
        title: request.kind === "run" ? request.command : "zsh",
        kind: request.kind,
        channelId: request.kind === "shell" ? (request.channelId ?? "") : "",
        ...(request.kind === "run" ? { conversationId: request.conversationId } : {}),
        requestId,
        folder: "~/nessa",
        shell: "/bin/zsh",
        runsOn: "here",
        startedAtMs: now(),
        state: "running",
      }
      made.set(requestId, entry)
      screens.set(entry.id, { lines: [], typed: "" })
      publish([...terminals, entry])
      return Promise.resolve(entry)
    },
    view(terminalId) {
      return sampleView({
        screen: () => screens.get(terminalId),
        painters: () => {
          const held = painters.get(terminalId) ?? new Set<() => void>()
          painters.set(terminalId, held)
          return held
        },
        type: (bytes) => type(terminalId, bytes),
      })
    },
    input: type,
    close(terminalId) {
      screens.delete(terminalId)
      publish(terminals.filter((each) => each.id !== terminalId))
      return Promise.resolve()
    },
    rename(terminalId, title) {
      publish(
        terminals.map((each) => (each.id === terminalId ? { ...each, title } : each)),
      )
      return Promise.resolve()
    },
  }
}

function sampleView({
  screen,
  painters,
  type,
}: {
  screen: () => { lines: readonly string[]; typed: string } | undefined
  painters: () => Set<() => void>
  type: (bytes: Uint8Array) => void
}): TerminalView {
  const listeners = new Set<(message: TerminalProtocolMessage) => void>()
  let size: TerminalFit | null = null
  const emit = (message: TerminalProtocolMessage) => {
    for (const listener of listeners) listener(message)
  }
  const row = (text: string, cols: number) =>
    Array.from({ length: cols }, (_, index) => [text[index] ?? "", 1, 0] as const)
  const paint = () => {
    const held = screen()
    if (!size || !held) return
    const all = [...held.lines, `${prompt}${held.typed}`]
    const shown = all.slice(-size.rows)
    const { cols, rows } = size
    emit({
      type: "frame",
      cursor: {
        col: Math.min(prompt.length + held.typed.length, cols - 1),
        row: shown.length - 1,
        visible: true,
      },
      rows: Array.from({ length: rows }, (_, y) => ({
        y,
        cells: row(shown[y] ?? "", cols),
      })),
      total: all.length,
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
      painters().add(paint)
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
      painters().delete(paint)
      listeners.clear()
    },
  }
}
