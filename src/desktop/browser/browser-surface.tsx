import { useCallback, useLayoutEffect, useRef, useState } from "react"
import { previewPane, type BrowserPage, type PreviewBounds } from "../../host/window"
import { RotateCw } from "lucide-react"
import { IconButton } from "../ui/icon-button"
import type { HTMLAttributes } from "react"
import { browserFavicons } from "./favicon-cache"
import type { BrowserLocation } from "./browser-view"
import "./browser-view.css"

function address(text: string): string {
  const input = text.trim()
  if (!input) throw Error("Enter a web address")
  const local = /^(?:localhost|127\.0\.0\.1|\[::1\])(?=[:/?#]|$)/i.test(input)
  const url = new URL(
    local
      ? "http://" + input
      : /^[a-z][a-z\d+.-]*:/i.test(input)
        ? input
        : "https://" + input,
  )
  if (
    !["http:", "https:"].includes(url.protocol) ||
    !url.hostname ||
    url.username ||
    url.password
  )
    throw Error("Enter an HTTP or HTTPS address")
  return url.href
}

/** A native sibling view cannot be clipped by CSS. Hide it when the desktop
 * has a modal, popup, or clipped pane over the slot. The address bar stays in
 * the trusted desktop page even when navigation changes the child's origin. */
function viewport(slot: HTMLElement): PreviewBounds | null {
  if (slot.closest("[inert], [hidden], [aria-hidden=true]")) return null
  const rect = slot.getBoundingClientRect()
  const left = Math.max(0, rect.left)
  const top = Math.max(0, rect.top)
  const right = Math.min(innerWidth, rect.right)
  const bottom = Math.min(innerHeight, rect.bottom)
  if (right - left < 2 || bottom - top < 2) return null
  const overlays = document.querySelectorAll(
    '[role="dialog"],[role="menu"],[role="listbox"]',
  )
  for (const overlay of overlays) {
    const box = overlay.getBoundingClientRect()
    if (
      box.width &&
      box.height &&
      box.left < right &&
      box.right > left &&
      box.top < bottom &&
      box.bottom > top &&
      getComputedStyle(overlay).visibility === "visible"
    )
      return null
  }
  if (document.elementFromPoint((left + right) / 2, (top + bottom) / 2) !== slot)
    return null
  const zoom = Number(document.documentElement.dataset.zoom ?? 1)
  return {
    left: left * zoom,
    top: top * zoom,
    width: (right - left) * zoom,
    height: (bottom - top) * zoom,
  }
}

/** The mounted native child and its trusted navigation controls. */
export function BrowserSurface({
  active,
  initialUrl,
  onLocationChange,
  onAttach,
  className,
  ...region
}: HTMLAttributes<HTMLElement> & {
  active: boolean
  initialUrl: string
  onLocationChange: (location: BrowserLocation) => void
  onAttach: () => void
}) {
  const [draft, setDraft] = useState(initialUrl)
  const [page, setPage] = useState<BrowserPage | null>(null)
  const [error, setError] = useState("")
  const [ready, setReady] = useState(false)
  const slot = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const owner = useRef<string | null>(null)
  const native = useRef(false)
  const editing = useRef(false)
  const opening = useRef(false)
  const current = useRef("")
  const favicon = useRef<string | null>(null)
  const resume = useRef(initialUrl)
  const visible = useRef(active)
  useLayoutEffect(() => {
    const key = crypto.randomUUID()
    owner.current = key
    return () => {
      owner.current = null
      native.current = false
      void previewPane(key, { kind: "close" }).catch(() => {})
    }
  }, [])
  const visit = useCallback(
    async (text: string) => {
      const key = owner.current
      if (!key || !slot.current || opening.current) return
      opening.current = true
      try {
        const url = address(text)
        setError("")
        if (native.current) await previewPane(key, { kind: "navigate", url })
        else {
          const bounds = visible.current ? viewport(slot.current) : null
          onAttach()
          await previewPane(key, { kind: "show", url, bounds })
        }
        if (owner.current !== key) {
          await previewPane(key, { kind: "close" })
          return
        }
        native.current = true
        current.current = url
        favicon.current = browserFavicons.lookup(url)
        onLocationChange({ url, favicon: favicon.current })
        if (!visible.current) await previewPane(key, { kind: "place", bounds: null })
        editing.current = false
        input.current?.blur()
        setReady(true)
      } catch (cause) {
        if (owner.current === key)
          setError(cause instanceof Error ? cause.message : String(cause))
      } finally {
        opening.current = false
      }
    },
    [onAttach, onLocationChange],
  )
  useLayoutEffect(() => {
    visible.current = active
    const key = owner.current
    if (!key) return
    if (!active) {
      if (native.current)
        void previewPane(key, { kind: "place", bounds: null }).catch(() => {})
      return
    }
    if (!native.current) {
      if (resume.current) {
        queueMicrotask(() => {
          if (owner.current !== key || !visible.current || !resume.current) return
          const target = resume.current
          resume.current = ""
          void visit(target)
        })
      } else input.current?.focus()
    }
    if (!ready) return
    let stopped = false
    let timer: ReturnType<typeof setTimeout>
    let ticksUntilRead = 0
    let lastBounds = ""
    const tick = async () => {
      if (stopped || owner.current !== key) return
      if (native.current && slot.current) {
        try {
          const bounds = visible.current ? viewport(slot.current) : null
          const geometry = JSON.stringify(bounds)
          if (geometry !== lastBounds) {
            await previewPane(key, { kind: "place", bounds })
            lastBounds = geometry
          }
          if (visible.current && ticksUntilRead-- <= 0 && owner.current === key) {
            ticksUntilRead = 7
            const observed = await previewPane(key, { kind: "read" })
            if (observed && owner.current === key) {
              setPage((previous) =>
                previous?.url === observed.url &&
                previous.canGoBack === observed.canGoBack &&
                previous.canGoForward === observed.canGoForward
                  ? previous
                  : observed,
              )
              if (observed.url && observed.url !== "about:blank") {
                const moved = current.current !== observed.url
                const icon = observed.faviconSettled
                  ? observed.favicon
                  : moved
                    ? browserFavicons.lookup(observed.url)
                    : favicon.current
                if (moved || favicon.current !== icon) {
                  if (observed.faviconSettled)
                    browserFavicons.remember(observed.url, icon)
                  favicon.current = icon
                  onLocationChange({ url: observed.url, favicon: icon })
                }
                current.current = observed.url
                if (!editing.current) setDraft(observed.url)
              }
            }
          }
        } catch (cause) {
          if (owner.current === key)
            setError(cause instanceof Error ? cause.message : String(cause))
        }
      }
      if (!stopped && owner.current === key) timer = setTimeout(tick, 100)
    }
    void tick()
    return () => {
      stopped = true
      clearTimeout(timer)
    }
  }, [active, ready, onLocationChange, visit])
  function command(kind: "back" | "forward" | "reload" | "openInBrowser") {
    const key = owner.current
    if (key)
      void previewPane(key, { kind }).catch((cause) => {
        if (owner.current === key)
          setError(cause instanceof Error ? cause.message : String(cause))
      })
  }
  return (
    <section
      className={["workspace-browser", className].filter(Boolean).join(" ")}
      {...region}
      hidden={!active}
    >
      <div className="workspace-browser-toolbar">
        <IconButton
          icon="back"
          label="Back"
          disabled={!page?.canGoBack}
          onClick={() => command("back")}
        />
        <IconButton
          icon="forward"
          label="Forward"
          disabled={!page?.canGoForward}
          onClick={() => command("forward")}
        />
        <form
          onSubmit={(event) => {
            event.preventDefault()
            void visit(draft)
          }}
        >
          <input
            ref={input}
            aria-label="Web address"
            placeholder="Enter a web address"
            type="text"
            inputMode="url"
            autoCapitalize="none"
            autoComplete="off"
            spellCheck={false}
            value={draft}
            onFocus={() => {
              editing.current = true
            }}
            onBlur={() => {
              editing.current = false
            }}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setDraft(current.current)
                input.current?.blur()
              }
            }}
          />
          <IconButton type="submit" icon="enter" label="Go" disabled={!draft.trim()} />
        </form>
        <IconButton
          icon={<RotateCw />}
          label="Reload"
          disabled={!ready}
          onClick={() => command("reload")}
        />
        <IconButton
          icon="open"
          label="Open in browser"
          disabled={!ready}
          onClick={() => command("openInBrowser")}
        />
      </div>
      {error && <p role="alert">{error}</p>}
      <div ref={slot} className="workspace-browser-page" />
    </section>
  )
}
