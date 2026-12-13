import {
  useCallback,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
  type Ref,
} from "react"
import {
  listenBrowserBlocked,
  listenBrowserPasskey,
  listenBrowserPopup,
  previewPane,
  type BrowserPage,
} from "../../host/window"
import { useElapsed } from "../../clock"
import { RotateCw } from "lucide-react"
import { IconButton } from "../ui/icon-button"
import type { HTMLAttributes } from "react"
import { browserAddress } from "./browser-address"
import { registerBrowserSurface } from "./browser-session"
import { templateOf, useSearchEngine } from "./search-engine"
import { browserFailureMessage } from "./browser-failure"
import { PasskeyFallback } from "./passkey-fallback"
import { browserViewport } from "./browser-viewport"
import { browserFavicons } from "./favicon-cache"
import type { BrowserLocation } from "./browser-view"
import "./browser-view.css"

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
  takePicture?(): void
}

export type BrowserPicture = { url: string; image: string }

const coverFreshMs = 4_000
const settleTicks = 12
const refreshTicks = 150
const hiddenReadMs = 1_000

function coveredByCard(): boolean {
  return document.querySelector("[data-browser-card]") !== null
}

/** The mounted native child and its trusted navigation controls. */
export function BrowserSurface({
  active,
  initialUrl,
  onLocationChange,
  onPicture,
  onPageGone,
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
  onPicture?: (picture: BrowserPicture) => void
  onPageGone?: () => void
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
  const title = useRef<string | null>(null)
  const audible = useRef(false)
  const asked = useRef(0)
  const frame = useRef<(BrowserPicture & { at: number }) | null>(null)
  const [cover, setCover] = useState<string | null>(null)
  const [popupOpen, setPopupOpen] = useState(false)
  const [passkeyNotice, setPasskeyNotice] = useState(false)
  const [engine] = useSearchEngine()
  const resume = useRef(initialUrl)
  const visible = useRef(active)
  const now = useElapsed()
  const pictureListener = useRef(onPicture)
  const goneListener = useRef(onPageGone)
  useLayoutEffect(() => {
    pictureListener.current = onPicture
    goneListener.current = onPageGone
  }, [onPicture, onPageGone])
  const takePicture = useCallback(async () => {
    const key = owner.current
    if (!key || !native.current || opening.current) return
    const ask = ++asked.current
    const generation = navigation.current
    const page = await previewPane(key, { kind: "snapshot" }).catch(() => null)
    if (
      owner.current !== key ||
      ask !== asked.current ||
      generation !== navigation.current ||
      !page?.snapshot ||
      page.url !== current.current
    )
      return
    const picture = { url: page.url, image: page.snapshot }
    frame.current = { ...picture, at: now() }
    pictureListener.current?.(picture)
  }, [now])
  const report = useCallback(
    (url: string) =>
      onLocationChange({
        url,
        favicon: favicon.current,
        title: title.current,
        audible: audible.current,
      }),
    [onLocationChange],
  )
  useImperativeHandle(
    controlRef,
    () => ({
      focusAddress() {
        input.current?.focus()
        input.current?.select()
      },
      takePicture() {
        void takePicture()
      },
    }),
    [takePicture],
  )
  useLayoutEffect(() => {
    const key = crypto.randomUUID()
    owner.current = key
    return () => {
      owner.current = null
      native.current = false
      onDetach()
      goneListener.current?.()
      void closeSurface(key)
    }
  }, [onDetach])
  const visitRef = useRef<(text: string) => Promise<void>>(async () => {})
  const session = useRef({
    close: async () => {
      const key = owner.current
      if (!key || !native.current) return
      await closeSurface(key)
      native.current = false
    },
    reopen: async () => {
      const url = current.current || resume.current
      if (url) await visitRef.current(url)
    },
  })
  useLayoutEffect(() => registerBrowserSurface(session.current), [])
  useLayoutEffect(() => {
    let live = true
    let stop = () => {}
    void Promise.all([
      listenBrowserPopup((popup) => {
        if (live && popup.key === owner.current) setPopupOpen(popup.open)
      }),
      listenBrowserBlocked((notice) => {
        if (live && notice.key === owner.current) setError(notice.message)
      }),
    ]).then((stops) => {
      if (!live) stops.forEach((unlisten) => unlisten())
      else
        stop = () => {
          stops.forEach((unlisten) => unlisten())
        }
    })
    return () => {
      live = false
      stop()
    }
  }, [])
  useLayoutEffect(() => {
    let live = true
    let stop = () => {}
    void listenBrowserPasskey((notice) => {
      if (live && notice.key === owner.current) setPasskeyNotice(true)
    }).then((unlisten) => {
      if (!live) unlisten()
      else stop = unlisten
    })
    return () => {
      live = false
      stop()
    }
  }, [])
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
        url = await resolveAddress(
          browserAddress(text, templateOf(engine)),
          () => owner.current === key,
        )
      } catch (cause) {
        if (owner.current === key) setError(browserFailureMessage(cause))
        opening.current = false
        return
      }
      try {
        if (owner.current !== key) return
        navigation.current++
        setError("")
        setPasskeyNotice(false)
        const creating = !native.current
        const page = !creating
          ? await previewPane(key, { kind: "navigate", url })
          : await previewPane(key, {
              kind: "show",
              url,
              bounds: visible.current ? browserViewport(slot.current) : null,
            })
        if (owner.current === key && page?.blocked) setError(page.blocked)
        if (owner.current !== key) {
          await closeSurface(key)
          return
        }
        native.current = true
        current.current = url
        favicon.current = browserFavicons.lookup(url)
        title.current = null
        audible.current = false
        report(url)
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
    [engine, fail, onAttach, report, resolveAddress],
  )
  visitRef.current = visit
  const observe = useCallback(
    (observed: BrowserPage): boolean => {
      if (
        !observed.url ||
        observed.url === "about:blank" ||
        observed.url.startsWith("data:")
      )
        return false
      const moved = current.current !== observed.url
      const icon = observed.faviconSettled
        ? observed.favicon
        : moved
          ? browserFavicons.lookup(observed.url)
          : favicon.current
      const named = observed.title ?? null
      if (
        moved ||
        favicon.current !== icon ||
        title.current !== named ||
        audible.current !== observed.audible
      ) {
        if (observed.faviconSettled) browserFavicons.remember(observed.url, icon)
        favicon.current = icon
        title.current = named
        audible.current = observed.audible
        report(observed.url)
      }
      if (moved) {
        frame.current = null
        navigation.current++
        setError("")
      }
      current.current = observed.url
      if (!editing.current) setDraft(observed.url)
      return moved
    },
    [report],
  )
  useLayoutEffect(() => {
    visible.current = active
    const key = owner.current
    if (!key) return
    if (!active) {
      setCover(null)
      if (native.current)
        void previewPane(key, { kind: "place", bounds: null }).catch((cause) => {
          if (!visible.current) fail(key, cause)
        })
      if (!ready) return
      let stopped = false
      let timer: ReturnType<typeof setTimeout>
      const listen = async () => {
        if (stopped || owner.current !== key) return
        if (native.current && !opening.current) {
          const generation = navigation.current
          let observed: BrowserPage | null
          try {
            observed = await previewPane(key, { kind: "read" })
          } catch (cause) {
            if (!stopped && navigation.current === generation) fail(key, cause)
            return
          }
          if (
            observed &&
            !stopped &&
            !visible.current &&
            generation === navigation.current &&
            owner.current === key
          ) {
            if (observe(observed)) setPasskeyNotice(false)
            else if (observed.passkeyFallback) setPasskeyNotice(true)
          }
        }
        if (!stopped && owner.current === key) timer = setTimeout(listen, hiddenReadMs)
      }
      timer = setTimeout(listen, hiddenReadMs)
      return () => {
        stopped = true
        clearTimeout(timer)
      }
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
    let ticksUntilPicture = settleTicks
    let lastBounds = ""
    const tick = async () => {
      if (stopped || owner.current !== key) return
      if (native.current && slot.current) {
        const generation = navigation.current
        try {
          const bounds = visible.current ? browserViewport(slot.current) : null
          const shown = frame.current
          setCover(
            visible.current &&
              bounds === null &&
              shown !== null &&
              shown.url === current.current &&
              now() - shown.at < coverFreshMs &&
              coveredByCard()
              ? shown.image
              : null,
          )
          const geometry = JSON.stringify(bounds)
          if (geometry !== lastBounds) {
            await previewPane(key, { kind: "place", bounds })
            lastBounds = geometry
          }
          if (bounds && ticksUntilPicture-- <= 0) {
            ticksUntilPicture = refreshTicks
            void takePicture()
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
              if (observe(observed)) {
                setPasskeyNotice(false)
                ticksUntilPicture = settleTicks
              } else if (observed.passkeyFallback) setPasskeyNotice(true)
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
  }, [active, fail, ready, now, observe, takePicture, visit])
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
              cloud
                ? "Search or enter a web or cloud localhost address"
                : "Search or enter a web address"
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
        {popupOpen ? (
          <IconButton
            icon="close"
            label="Close sign-in"
            onClick={() => {
              const key = owner.current
              if (key) void previewPane(key, { kind: "closePopup" })
            }}
          />
        ) : null}
      </div>
      {passkeyNotice ? <PasskeyFallback onOpen={() => command("openInBrowser")} /> : null}
      {error && <p role="alert">{error}</p>}
      <div ref={slot} className="workspace-browser-page">
        {cover ? (
          <img alt="" className="workspace-browser-cover" src={cover} draggable={false} />
        ) : null}
      </div>
    </section>
  )
}
