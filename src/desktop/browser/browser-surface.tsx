import {
  useCallback,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
  type Ref,
} from "react"
import { previewPane, type BrowserPage } from "../../host/window"
import { RotateCw } from "lucide-react"
import { IconButton } from "../ui/icon-button"
import type { HTMLAttributes } from "react"
import { browserFailureMessage } from "./browser-failure"
import { browserViewport } from "./browser-viewport"
import { browserFavicons } from "./favicon-cache"
import type { BrowserLocation } from "./browser-view"
import "./browser-view.css"

function address(text: string): string {
  const input = text.trim()
  if (!input) throw Error("Enter a web address")
  const local = /^(?:localhost|127\.0\.0\.1|\[::1\])(?=[:/?#]|$)/i.test(input)
  // A dotted host followed by a numeric port can also match URL's scheme
  // grammar. Recognize that authority before parsing explicit protocols.
  const hostPort = /^[^/:?#@\s]+\.[^/:?#@\s]+:\d+(?=[/?#]|$)/u.test(input)
  const explicit = !hostPort && /^[a-z][a-z\d+.-]*:/i.test(input)
  const target = local ? "http://" + input : explicit ? input : "https://" + input
  const url = new URL(target)
  if (
    !["http:", "https:"].includes(url.protocol) ||
    !url.hostname ||
    url.username ||
    url.password
  )
    throw Error("Enter an HTTP or HTTPS address")
  return url.href
}

async function closeSurface(key: string) {
  try {
    await previewPane(key, { kind: "close" })
  } catch (cause) {
    console.warn("Browser view close failed; hiding before retry", key, cause)
    try {
      await previewPane(key, { kind: "place", bounds: null })
    } catch (hideError) {
      console.warn("Browser view could not be hidden", key, hideError)
    }
    try {
      await previewPane(key, { kind: "close" })
    } catch (closeError) {
      console.error("Browser view cleanup failed", key, closeError)
    }
  }
}

/** What the window may ask of a mounted browser without reaching into it. */
export interface BrowserControls {
  /** Puts the caret in the address bar with the address selected, as ⌘L does in a browser. */
  focusAddress(): void
}

/** The mounted native child and its trusted navigation controls. */
export function BrowserSurface({
  active,
  initialUrl,
  onLocationChange,
  onAttach,
  onFailure,
  onDetach,
  resolveAddress,
  cloud,
  initialError,
  controlRef,
  className,
  ...region
}: HTMLAttributes<HTMLElement> & {
  active: boolean
  initialUrl: string
  onLocationChange: (location: BrowserLocation) => void
  cloud: boolean
  initialError: string
  controlRef?: Ref<BrowserControls>
  resolveAddress: (url: string, stillMounted: () => boolean) => Promise<string>
  onAttach: (visible: boolean) => void
  onDetach: () => void
  onFailure: (cause: unknown) => void
}) {
  const [draft, setDraft] = useState(initialUrl)
  const [page, setPage] = useState<BrowserPage | null>(null)
  const [error, setError] = useState(initialError)
  const [ready, setReady] = useState(false)
  const slot = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const owner = useRef<string | null>(null)
  const native = useRef(false)
  const navigation = useRef(0)
  const editing = useRef(false)
  const opening = useRef(false)
  const current = useRef("")
  const favicon = useRef<string | null>(null)
  const resume = useRef(initialUrl)
  const visible = useRef(active)
  useImperativeHandle(
    controlRef,
    () => ({
      focusAddress() {
        input.current?.focus()
        input.current?.select()
      },
    }),
    [],
  )
  useLayoutEffect(() => {
    const key = crypto.randomUUID()
    owner.current = key
    return () => {
      owner.current = null
      native.current = false
      onDetach()
      void closeSurface(key)
    }
  }, [onDetach])
  const fail = useCallback(
    (key: string, cause: unknown) => {
      if (owner.current !== key) return
      owner.current = null
      onFailure(cause)
    },
    [onFailure],
  )
  const visit = useCallback(
    async (text: string) => {
      const key = owner.current
      if (!key || !slot.current || opening.current) return
      opening.current = true
      let url: string
      try {
        url = await resolveAddress(address(text), () => owner.current === key)
      } catch (cause) {
        if (owner.current === key) setError(browserFailureMessage(cause))
        opening.current = false
        return
      }
      try {
        if (owner.current !== key) return
        navigation.current++
        setError("")
        const creating = !native.current
        if (!creating) await previewPane(key, { kind: "navigate", url })
        else {
          const bounds = visible.current ? browserViewport(slot.current) : null
          await previewPane(key, { kind: "show", url, bounds })
        }
        if (owner.current !== key) {
          await closeSurface(key)
          return
        }
        native.current = true
        current.current = url
        favicon.current = browserFavicons.lookup(url)
        onLocationChange({ url, favicon: favicon.current })
        if (creating) onAttach(visible.current)
        if (!visible.current) await previewPane(key, { kind: "place", bounds: null })
        editing.current = false
        input.current?.blur()
        setReady(true)
      } catch (cause) {
        fail(key, cause)
      } finally {
        opening.current = false
      }
    },
    [fail, onAttach, onLocationChange, resolveAddress],
  )
  useLayoutEffect(() => {
    visible.current = active
    const key = owner.current
    if (!key) return
    if (!active) {
      if (native.current)
        void previewPane(key, { kind: "place", bounds: null }).catch((cause) => {
          if (!visible.current) fail(key, cause)
        })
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
        const generation = navigation.current
        try {
          const bounds = visible.current ? browserViewport(slot.current) : null
          const geometry = JSON.stringify(bounds)
          if (geometry !== lastBounds) {
            await previewPane(key, { kind: "place", bounds })
            lastBounds = geometry
          }
          if (visible.current && ticksUntilRead-- <= 0 && owner.current === key) {
            ticksUntilRead = 7
            const observed = await previewPane(key, { kind: "read" })
            if (
              observed &&
              !stopped &&
              !opening.current &&
              generation === navigation.current &&
              owner.current === key
            ) {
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
          if (!stopped && navigation.current === generation) fail(key, cause)
        }
      }
      if (!stopped && owner.current === key) timer = setTimeout(tick, 100)
    }
    void tick()
    return () => {
      stopped = true
      clearTimeout(timer)
    }
  }, [active, fail, ready, onLocationChange, visit])
  function command(kind: "back" | "forward" | "reload" | "openInBrowser") {
    const key = owner.current
    if (key)
      void previewPane(key, { kind }).catch((cause) => {
        if (owner.current !== key) return
        if (kind === "openInBrowser") setError(browserFailureMessage(cause))
        else fail(key, cause)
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
        <IconButton
          icon={<RotateCw />}
          label="Reload"
          disabled={!ready}
          onClick={() => command("reload")}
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
            placeholder={
              cloud ? "Web address or cloud localhost URL" : "Enter a web address"
            }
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
        </form>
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
