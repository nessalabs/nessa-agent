import {
  useEffect,
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type Ref,
} from "react"
import { DesktopIcon } from "../ui/icons/icon-provider"
import { addressRows, shownAddress, type AddressRow } from "./address-rows"
import type { Visit } from "./browser-everyday"
import { browserFavicons } from "./favicon-cache"
import { useBrowserOverlay } from "./overlay-hold"
import { Kbd } from "@nessa-ui/react/kbd"
import "./address-bar.css"

export type AddressControls = { edit(): void }

export function AddressBar({
  url,
  title,
  favicon,
  template,
  engine,
  placeholder,
  controlRef,
  find,
  onGo,
  onAsk,
  onPrepare,
  children,
}: {
  url: string
  title: string | null
  favicon: string | null
  template: string
  engine: string
  placeholder: string
  controlRef?: Ref<AddressControls>
  find: (query: string) => Promise<readonly Visit[]>
  onGo: (url: string) => void
  onAsk?: (query: string) => void
  onPrepare?: () => void
  children?: ReactNode
}) {
  const [editing, setEditing] = useState(false)
  const [typed, setTyped] = useState<string | null>(null)
  const text = typed ?? url
  const [at, setAt] = useState(0)
  const [found, setFound] = useState<{ query: string; visits: readonly Visit[] }>({
    query: "",
    visits: [],
  })
  const [chose, setChose] = useState(false)
  const [asks, setAsks] = useState(0)
  const input = useRef<HTMLInputElement>(null)
  const asked = useRef(0)
  const list = useId()
  const atRest = useRef<HTMLButtonElement>(null)
  const refocus = useRef(false)
  const query = text === url ? "" : text.trim()
  const visits = found.query === query ? found.visits : []
  const rows = editing
    ? addressRows(text === url ? "" : text, {
        template,
        visits,
        canAsk: onAsk !== undefined,
        skip: url,
      })
    : []
  const open = editing && rows.length > 0
  useBrowserOverlay(open, `${rows.length}`)
  const shown = Math.min(at, Math.max(rows.length - 1, 0))
  const lookup = (value: string) => {
    const ask = ++asked.current
    const wanted = value === url ? "" : value.trim()
    void find(wanted)
      .catch(() => [])
      .then((visits) => {
        if (ask === asked.current) setFound({ query: wanted, visits })
      })
  }
  const edit = () => {
    onPrepare?.()
    setTyped(null)
    setAt(0)
    setChose(false)
    setAsks((count) => count + 1)
    setEditing(true)
    lookup(url)
  }
  useImperativeHandle(controlRef, () => ({ edit }))
  useEffect(() => {
    if (!editing) {
      if (refocus.current) atRest.current?.focus()
      refocus.current = false
      return
    }
    input.current?.focus()
    input.current?.select()
  }, [editing, asks])
  const untouched = editing && typed === null
  useLayoutEffect(() => {
    if (untouched) input.current?.select()
  }, [untouched, url])
  const stop = () => {
    asked.current += 1
    setEditing(false)
    setFound({ query: "", visits: [] })
  }
  const pick = (row: AddressRow) => {
    stop()
    if (row.kind === "ask") onAsk?.(row.query)
    else onGo(row.url)
  }
  const { host, rest } = shownAddress(url, title)
  return (
    <div className="browser-address-box">
      {editing ? (
        <div className="browser-address" data-editing="">
          <input
            ref={input}
            aria-label="Web address"
            placeholder={placeholder}
            type="text"
            inputMode="url"
            autoCapitalize="none"
            autoComplete="off"
            spellCheck={false}
            role="combobox"
            aria-expanded={open}
            aria-controls={list}
            aria-activedescendant={open ? `${list}-${shown}` : undefined}
            value={text}
            onChange={(event) => {
              setTyped(event.target.value)
              setAt(0)
              setChose(false)
              lookup(event.target.value)
            }}
            onSelect={({ currentTarget: field }) => {
              const whole =
                field.selectionStart === 0 && field.selectionEnd === field.value.length
              if (untouched && !whole) setTyped(field.value)
            }}
            onBlur={stop}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return
              if (event.key === "Escape") {
                event.preventDefault()
                refocus.current = true
                stop()
              } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
                if (rows.length === 0) return
                event.preventDefault()
                const step = event.key === "ArrowDown" ? 1 : -1
                setAt((shown + step + rows.length) % rows.length)
                setChose(true)
              } else if (event.key === "Enter") {
                event.preventDefault()
                const row = rows[shown]
                if (text.trim() === url && !chose) {
                  refocus.current = true
                  stop()
                } else if (row) pick(row)
              }
            }}
          />
          {open ? (
            <div
              id={list}
              role="listbox"
              aria-label="Go to"
              className="browser-address-rows"
              data-cover="address-rows"
            >
              {rows.map((row, index) => (
                <Row
                  key={`${row.kind}:${row.kind === "ask" ? row.query : row.url}`}
                  id={`${list}-${index}`}
                  row={row}
                  engine={engine}
                  selected={index === shown}
                  onPoint={() => setAt(index)}
                  onPick={() => pick(row)}
                />
              ))}
            </div>
          ) : null}
        </div>
      ) : (
        <button
          ref={atRest}
          type="button"
          className="browser-address"
          aria-label="Web address"
          data-url={url}
          onPointerEnter={onPrepare}
          onClick={edit}
        >
          {url ? (
            <>
              {favicon ? (
                <img className="browser-address-favicon" src={favicon} alt="" />
              ) : null}
              <span className="browser-address-host">{host}</span>
              {rest ? <span className="browser-address-rest">/ {rest}</span> : null}
            </>
          ) : (
            <span className="browser-address-rest">{placeholder}</span>
          )}
        </button>
      )}
      {children}
    </div>
  )
}

function Row({
  id,
  row,
  engine,
  selected,
  onPoint,
  onPick,
}: {
  id: string
  row: AddressRow
  engine: string
  selected: boolean
  onPoint: () => void
  onPick: () => void
}) {
  const [main, quiet, icon] = rowParts(row, engine)
  return (
    <div
      id={id}
      role="option"
      aria-selected={selected}
      className="browser-address-row"
      data-row={row.kind}
      onMouseMove={selected ? undefined : onPoint}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onPick}
    >
      <span className="browser-address-row-icon">{icon}</span>
      <span className="browser-address-row-main">{main}</span>
      {quiet ? <span className="browser-address-row-quiet">{quiet}</span> : null}
      {selected ? <Kbd className="browser-address-row-key">↵</Kbd> : null}
    </div>
  )
}

function rowParts(row: AddressRow, engine: string): [string, string, ReactNode] {
  switch (row.kind) {
    case "search":
      return [row.query, `${engine} search`, <DesktopIcon name="search" size={14} />]
    case "ask":
      return [row.query, "Ask in a chat", <DesktopIcon name="newSession" size={14} />]
    case "site":
      return [hostPath(row.url), "Open", <SiteIcon url={row.url} />]
    case "visit":
      return [
        row.title || hostPath(row.url),
        hostPath(row.url),
        <SiteIcon url={row.url} />,
      ]
  }
}

function SiteIcon({ url }: { url: string }) {
  const favicon = browserFavicons.peek(url)
  return favicon ? (
    <img className="browser-address-favicon" src={favicon} alt="" />
  ) : (
    <DesktopIcon name="site" size={14} />
  )
}

function hostPath(url: string): string {
  if (!URL.canParse(url)) return url
  const at = new URL(url)
  const path = at.pathname === "/" ? "" : at.pathname
  return `${at.host.replace(/^www\./, "")}${path}`
}
