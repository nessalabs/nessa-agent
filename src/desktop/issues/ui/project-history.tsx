import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { GroupHeader } from "@nessa-ui/react/group-header"
import { SearchField } from "@nessa-ui/react/search-field"
import { useNow } from "../../../clock"
import {
  forgetVisit,
  listHistory,
  listenHistory,
  type VisitRow,
} from "../../browser/browser-everyday"
import { ClearBrowsingDialog } from "../../browser/clear-browsing"
import { browserFavicons } from "../../browser/favicon-cache"
import { historyGroups } from "../../browser/history-groups"
import { clockTime } from "../../model/day-label"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { IconButton } from "../../ui/icon-button"
import { ListRow } from "../../ui/list-row"
import "./project-chats.css"
import "./project-history.css"

export function ProjectHistory({ onOpen }: { onOpen: (url: string) => void }) {
  const [query, setQuery] = useState("")
  const [rows, setRows] = useState<VisitRow[] | null>(null)
  const [more, setMore] = useState(false)
  const [unavailable, setUnavailable] = useState(false)
  const [clearing, setClearing] = useState(false)
  const asked = useRef(0)
  const now = useNow(60_000)
  const pages = useRef(1)
  const load = useCallback(async (search: string, count: number) => {
    const ask = ++asked.current
    const found: VisitRow[] = []
    let more = false
    for (let at = 0; at < count; at++) {
      const page = await listHistory(search, found.at(-1)?.id)
      if (ask !== asked.current) return
      if (page === null) {
        setUnavailable(true)
        setRows([])
        setMore(false)
        return
      }
      found.push(...page.rows)
      more = page.more
      if (!more) break
    }
    setUnavailable(false)
    setRows(found)
    setMore(more)
  }, [])
  useEffect(() => {
    pages.current = 1
    void load(query, 1)
  }, [load, query])
  useEffect(() => {
    let live = true
    let stop = () => {}
    let timer: ReturnType<typeof setTimeout> | undefined
    void listenHistory(() => {
      clearTimeout(timer)
      timer = setTimeout(() => {
        if (live) void load(query, pages.current)
      }, 300)
    }).then((unlisten) => {
      if (live) stop = unlisten
      else unlisten()
    })
    return () => {
      live = false
      clearTimeout(timer)
      stop()
    }
  }, [load, query])
  const groups = useMemo(() => historyGroups(rows ?? [], now), [rows, now])
  const forget = (row: VisitRow) => {
    setRows((shown) => shown?.filter((each) => each.id !== row.id) ?? shown)
    void forgetVisit(row.id)
  }
  const searched = query.trim()
  return (
    <div className="project-chats project-history desktop-slim-scroll">
      <div className="project-chats-in">
        <div className="project-chats-head">
          <h1 className="project-chats-title">History</h1>
          <SearchField
            className="project-chats-search"
            aria-label="Search history"
            placeholder="Search"
            value={query}
            onValueChange={setQuery}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setQuery("")
                event.currentTarget.blur()
              }
            }}
          />
          <Button
            variant="tinted"
            size="30"
            className="project-history-clear"
            disabled={
              unavailable || (rows !== null && rows.length === 0 && !query.trim())
            }
            onClick={() => setClearing(true)}
          >
            Clear browsing data…
          </Button>
        </div>
        {rows === null ? null : groups.length === 0 ? (
          <EmptyState
            className="project-chats-empty"
            title={
              unavailable
                ? "History is kept by the desktop app"
                : searched
                  ? `No pages match “${searched}”`
                  : "No history yet"
            }
          />
        ) : (
          groups.map((group) => (
            <section
              key={group.id}
              className="project-chats-group"
              data-day={group.id}
              aria-label={group.label}
            >
              <GroupHeader label={group.label} />
              <ul className="project-chats-rows">
                {group.rows.map((row) => (
                  <HistoryRow key={row.id} row={row} onOpen={onOpen} onForget={forget} />
                ))}
              </ul>
            </section>
          ))
        )}
        {more && rows && rows.length > 0 ? (
          <div className="project-history-more">
            <Button
              variant="plain"
              size="30"
              onClick={() => {
                pages.current += 1
                void load(query, pages.current)
              }}
            >
              Show older
            </Button>
          </div>
        ) : null}
      </div>
      {clearing ? <ClearBrowsingDialog onClose={() => setClearing(false)} /> : null}
    </div>
  )
}

function HistoryRow({
  row,
  onOpen,
  onForget,
}: {
  row: VisitRow
  onOpen: (url: string) => void
  onForget: (row: VisitRow) => void
}) {
  const icon = URL.canParse(row.url) ? browserFavicons.peek(row.url) : null
  const host = URL.canParse(row.url) ? new URL(row.url).host : row.url
  return (
    <li className="project-chats-item project-history-item" data-visit={row.id}>
      <ListRow
        as="button"
        className="project-chats-row project-history-row"
        leading={
          icon ? (
            <img alt="" className="browser-tab-favicon" src={icon} draggable={false} />
          ) : (
            <DesktopIcon name="site" />
          )
        }
        title={row.title || host}
        description={row.url}
        trailing={<span className="project-chats-time">{clockTime(row.at)}</span>}
        onClick={() => onOpen(row.url)}
      />
      <IconButton
        icon="close"
        size="sm"
        className="project-history-forget"
        label={`Remove ${row.title || host} from history`}
        onClick={() => onForget(row)}
      />
    </li>
  )
}
