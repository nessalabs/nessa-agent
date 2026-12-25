import { giveKeyboardBack } from "../../../widgets/app/adapters/dom/frame-focus"
import {
  Fragment,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from "react"
import { GroupHeader } from "@nessa-ui/react/group-header"
import { Kbd } from "@nessa-ui/react/kbd"
import { composing } from "../../../ui/composing"
import { DesktopIcon } from "../../../ui/icons"
import { isDefaultChannel } from "../../application/workspace-state"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannels, selectListedSessions } from "../../adapters/store/selectors"
import { useNow } from "../../../../clock"
import { focusInFront, performanceFocusClock } from "../../adapters/dom/focus"
import { isMac } from "../../../adapters/platform"
import { commandKey, commandLabel } from "../../../model/keyboard"
import { agentName, agentOf } from "../../model/workspace-index"
import { TerminalIcon } from "../terminals/terminal-icon"
import { terminalAgentOf } from "../../model/terminal"
import { switcherRows, type SwitcherRow } from "../../model/session-search"
import { sessionTime } from "../../model/time-labels"
import { AgentTile } from "../chrome/agent-tile"
import { usePaneViews } from "../app-content"
import { useTerminalSource } from "../terminals/terminal-source"
import { ListRow } from "../../../ui/list-row"
import { useWorkspaceFrame } from "../workspace-frame"
import "./quick-switcher.css"

export type SwitcherMode = "open" | "split"

/** Characters of `text` at `hits` drawn brighter, as the search matched them. */
function Highlight({ text, hits }: { text: string; hits: readonly number[] }) {
  if (hits.length === 0) return <>{text}</>
  const matched = new Set(hits)
  return (
    <>
      {[...text].map((char, index) =>
        matched.has(index) ? (
          <mark key={index} className="workspace-hit">
            {char}
          </mark>
        ) : (
          <Fragment key={index}>{char}</Fragment>
        ),
      )}
    </>
  )
}

/**
 * Jump to a session or channel, or start one, by typing (⌘K); in `split`
 * mode, what is picked opens beside the focused pane. The rows and their
 * order are the model's (`model/session-search.ts`); this only draws them
 * and moves through them. Modal: focus stays in the field.
 */
/**
 * A pick hands the caret to what is in front — the focused pane's composer — which may still be
 * filling in (`focusInFront` keeps looking through the pane's flight). The try is kept so it
 * can be called off — by the switcher opening again, or the person pressing
 * somewhere else first — rather than land the caret after they moved on.
 */
let stopHanding: () => void = () => {}

function handToComposer() {
  stopHanding()
  const finish = () => {
    window.removeEventListener("pointerdown", callOff, true)
    stopHanding = () => {}
  }
  // Landed (or given up), there is nothing left to call off: the listener goes.
  const stop = focusInFront(document, performanceFocusClock, finish)
  const callOff = () => {
    stop()
    finish()
  }
  window.addEventListener("pointerdown", callOff, true)
  stopHanding = callOff
}

export function QuickSwitcher({
  mode,
  channelId,
  only,
  onClose,
  onPick,
}: {
  mode: SwitcherMode
  /** The channel a new session would start in. */
  channelId: string
  only?: string
  onClose: () => void
  /** `beside` when the command key was held, or the switcher opened to split. */
  onPick: (row: SwitcherRow, beside: boolean) => void
}) {
  const listed = useWorkspaceSelector(selectListedSessions)
  const sessions = useMemo(
    () =>
      only === undefined ? listed : listed.filter((each) => each.channelId === only),
    [listed, only],
  )
  const channels = useWorkspaceSelector(selectChannels)
  // Terminals are offered only in a window that can open them.
  const terminalSource = useTerminalSource()
  const terminalEntries = useWorkspaceSelector((state) => state.workspace.terminals)
  const terminals = useMemo(
    () =>
      terminalSource
        ? Object.values(terminalEntries).filter(
            (each) => only === undefined || each.channelId === only,
          )
        : null,
    [terminalSource, terminalEntries, only],
  )
  const appViews = usePaneViews()
  const [query, setQuery] = useState("")
  const [active, setActive] = useState(0)
  const inputRef = useRef<HTMLInputElement>(null)
  const dialogRef = useRef<HTMLDivElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const now = useNow(60_000)
  const frame = useWorkspaceFrame()
  const newShortcut = frame.shortcut("newSession")
  const terminalShortcut = frame.shortcut("newTerminal")
  const channelName = (id: string) =>
    channels.find((channel) => channel.id === id)?.name ?? ""
  const inProject = (id: string) => (isDefaultChannel(id) ? "" : ` in ${channelName(id)}`)
  // What a row shows, by what it is: a session, a channel, or a new session.
  const rowParts = (row: SwitcherRow) => {
    switch (row.kind) {
      case "session":
        return {
          leading: <AgentTile model={row.session.model} size={20} />,
          title: <Highlight text={row.session.title} hits={row.hits} />,
          meta: `${channelName(row.session.channelId)} · ${agentName(agentOf(row.session.model))}`,
          trailing: sessionTime(row.session.updatedAt, now),
        }
      case "channel":
        return {
          leading: (
            <DesktopIcon name={row.channel.private ? "privateChannel" : "channel"} />
          ),
          title: <Highlight text={row.channel.name} hits={row.hits} />,
          meta: row.channel.topic,
        }
      case "terminal":
        return {
          leading: <TerminalIcon agent={terminalAgentOf(row.terminal)} size={20} />,
          title: <Highlight text={row.terminal.title} hits={row.hits} />,
          meta: `${channelName(row.terminal.channelId)} · Terminal`,
          trailing: sessionTime(row.terminal.startedAtMs, now),
        }
      case "app":
        return {
          leading: <DesktopIcon name="installApp" />,
          title: <Highlight text={row.entry.title} hits={row.hits} />,
          meta: row.entry.title === row.entry.appName ? "App" : row.entry.appName,
        }
      case "newTerminal":
        return {
          leading: <DesktopIcon name="terminal" />,
          title: `New terminal${inProject(row.channelId)}`,
          trailing: terminalShortcut ? <Kbd>{terminalShortcut}</Kbd> : null,
        }
      case "new":
        return row.text
          ? {
              leading: <DesktopIcon name="enter" />,
              title: `“${row.text}”`,
              meta: `new chat${inProject(row.channelId)}`,
            }
          : {
              leading: <DesktopIcon name="newSession" />,
              title: `New chat${inProject(row.channelId)}`,
              trailing: newShortcut ? <Kbd>{newShortcut}</Kbd> : null,
            }
    }
  }

  // Modal: focus stays in the field, even when a menu that just closed hands
  // focus back to its trigger a frame after the switcher opened. Closed
  // without a pick, focus goes back where it was; a pick hands it to the
  // focused pane's composer, wherever the pick put it.
  const picked = useRef(false)
  useEffect(() => {
    // A pick's caret still on its way from the last time — a new pane filling
    // in — is called off: the switcher has the keyboard now.
    stopHanding()
    const restore = document.activeElement as HTMLElement | null
    inputRef.current?.focus()
    const keep = (event: FocusEvent) => {
      if (!dialogRef.current?.contains(event.target as Node)) inputRef.current?.focus()
    }
    document.addEventListener("focusin", keep)
    return () => {
      document.removeEventListener("focusin", keep)
      if (picked.current) handToComposer()
      else if (restore) giveKeyboardBack(restore)
    }
  }, [])
  const choose = (row: SwitcherRow, beside: boolean) => {
    picked.current = true
    onPick(row, beside)
  }

  const rows = useMemo(
    () => switcherRows({ query, sessions, channels, channelId, terminals, appViews }),
    [query, sessions, channels, channelId, terminals, appViews],
  )
  const clamped = Math.min(active, rows.length - 1)

  useEffect(() => {
    listRef.current
      ?.querySelector<HTMLElement>(`[data-index="${clamped}"]`)
      ?.scrollIntoView({ block: "nearest" })
  }, [clamped])

  const markMore = () => {
    const list = listRef.current
    if (list)
      list.toggleAttribute(
        "data-more",
        list.scrollTop + list.clientHeight < list.scrollHeight - 1,
      )
  }
  useLayoutEffect(markMore, [rows])

  const onKeyDown = (event: ReactKeyboardEvent) => {
    if (composing(event)) return
    if (event.key === "Escape") {
      event.preventDefault()
      onClose()
    } else if (event.key === "ArrowDown" || (event.ctrlKey && event.key === "n")) {
      event.preventDefault()
      setActive((clamped + 1) % rows.length)
    } else if (event.key === "ArrowUp" || (event.ctrlKey && event.key === "p")) {
      event.preventDefault()
      setActive((clamped - 1 + rows.length) % rows.length)
    } else if (event.key === "Enter") {
      event.preventDefault()
      const row = rows[clamped]
      if (row) choose(row, mode === "split" || commandKey(event, isMac))
    } else if (event.key === "Tab") {
      event.preventDefault()
    }
  }

  return (
    <div
      className="workspace-overlay"
      onPointerDown={(event) => {
        if (event.target === event.currentTarget) onClose()
      }}
    >
      <div
        ref={dialogRef}
        className="workspace-switcher"
        role="dialog"
        aria-modal="true"
        aria-label={mode === "split" ? "Open beside" : "Jump to"}
        onKeyDown={onKeyDown}
      >
        <div className="workspace-switcher-field">
          <DesktopIcon name={mode === "split" ? "splitRight" : "search"} />
          <input
            ref={inputRef}
            role="combobox"
            aria-expanded="true"
            aria-controls="workspace-switcher-results"
            aria-activedescendant={
              rows[clamped] ? `workspace-result-${clamped}` : undefined
            }
            aria-autocomplete="list"
            placeholder={
              mode === "split"
                ? "Open beside the current pane…"
                : "Jump to a chat or project…"
            }
            value={query}
            spellCheck={false}
            onChange={(event) => {
              setQuery(event.target.value)
              setActive(0)
            }}
          />
        </div>
        <div
          className="workspace-results"
          id="workspace-switcher-results"
          role="listbox"
          ref={listRef}
          onScroll={markMore}
        >
          {resultGroups(rows).map((group) => {
            const options = group.items.map(({ row, index }) => (
              <ListRow
                key={rowKey(row)}
                id={`workspace-result-${index}`}
                role="option"
                aria-selected={index === clamped}
                selected={index === clamped}
                data-index={index}
                className="workspace-result"
                onPointerMove={() => index !== clamped && setActive(index)}
                onClick={(event) =>
                  choose(row, mode === "split" || commandKey(event, isMac))
                }
                {...rowParts(row)}
              >
                {index === clamped ? (
                  <RowKeys
                    beside={
                      mode === "split" ||
                      (row.kind === "app" && row.entry.opens === "beside")
                    }
                  />
                ) : null}
              </ListRow>
            ))
            // A row with no group (the bare "new session" line) stays an option
            // of the listbox. A named group owns its caption and its options.
            if (!group.label)
              return <Fragment key={`open-${group.items[0].index}`}>{options}</Fragment>
            return (
              <div
                key={`${group.label}-${group.items[0].index}`}
                role="group"
                aria-label={group.label}
              >
                {/* The kit caption is a heading. A listbox may expose only
                    groups and options, so the heading is hidden and the group
                    carries its name. */}
                <GroupHeader
                  aria-hidden="true"
                  className="workspace-results-group"
                  level={3}
                  size="dense"
                  tone="quiet"
                  label={group.label}
                />
                {options}
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}

/**
 * What ↩ does on the chosen row, said on the row itself rather than in a bar
 * of hints: open it — beside, when the switcher opened to put something
 * there — and, jumping, ⌘↩ to open it beside instead.
 */
function RowKeys({ beside }: { beside: boolean }) {
  return (
    <span className="workspace-result-keys" aria-hidden="true">
      {beside ? (
        <>
          Open Beside <Kbd>↩</Kbd>
        </>
      ) : (
        <>
          Open <Kbd>↩</Kbd>
          <span aria-hidden="true">·</span>
          Beside <Kbd>{commandLabel(isMac)}↩</Kbd>
        </>
      )}
    </span>
  )
}

/** Consecutive results that share a caption, in list order. */
function resultGroups(rows: readonly SwitcherRow[]) {
  const groups: { label: string; items: { row: SwitcherRow; index: number }[] }[] = []
  for (const [index, row] of rows.entries()) {
    const last = groups[groups.length - 1]
    if (last && last.label === row.group) last.items.push({ row, index })
    else groups.push({ label: row.group, items: [{ row, index }] })
  }
  return groups
}

function rowKey(row: SwitcherRow): string {
  if (row.kind === "session") return `session-${row.session.id}`
  if (row.kind === "channel") return `channel-${row.channel.id}`
  if (row.kind === "terminal") return `terminal-${row.terminal.id}`
  if (row.kind === "app") return `app-${row.entry.appId}/${row.entry.view}`
  if (row.kind === "newTerminal") return "new-terminal"
  return row.text ? "ask" : "new"
}
