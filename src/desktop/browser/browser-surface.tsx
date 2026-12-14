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
import {
  answerPermission,
  clearDownload,
  listenDownloads,
  listenOpenTab,
  listenPermission,
  loadDownloads,
  loadPermissions,
  openDownload,
  resetPermissions,
  revealDownload,
  searchHistory,
  showBrowserMenu,
  travelHistory,
  type DownloadRow,
  type PermissionAsk,
  type PermissionRow,
  type Visit,
} from "./browser-everyday"
import { DownloadList } from "./browser-downloads"
import { HistoryList } from "./browser-history"
import { PermissionMemory, PermissionPrompt } from "./browser-permission"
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

function originOf(url: string): string {
  try {
    return new URL(url).origin
  } catch {
    return ""
  }
}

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
  tabId,
  privateTab = false,
  onOpenTab,
  onPrivateChange,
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
  tabId?: string
  privateTab?: boolean
  onOpenTab?: (url: string, priv?: boolean) => void
  onPrivateChange?: (priv: boolean) => void
}) {
  const [draft, setDraft] = useState(initialUrl)
  const [page, setPage] = useState<BrowserPage | null>(null)
  const [error, setError] = useState(initialError)
  const [ready, setReady] = useState(false)
  const [downloadsOpen, setDownloadsOpen] = useState(false)
  const [downloads, setDownloads] = useState<DownloadRow[]>([])
  const [permission, setPermission] = useState<PermissionAsk | null>(null)
  const [remembered, setRemembered] = useState<PermissionRow[]>([])
  const [visits, setVisits] = useState<Visit[]>([])
  const [omitted, setOmitted] = useState(0)
  const [highlight, setHighlight] = useState(-1)
  const [priv, setPriv] = useState(privateTab)
  const privateRef = useRef(privateTab)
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
    const stops: Array<() => void> = []
    const keep = (unlisten: Promise<() => void>) => {
      void unlisten.then((stop) => {
        if (!live) stop()
        else stops.push(stop)
      })
    }
    keep(
      listenDownloads((event) => {
        if (live && event.private === privateRef.current) setDownloads(event.rows)
      }),
    )
    keep(
      listenPermission((ask) => {
        if (live && ask.key === owner.current) setPermission(ask)
      }),
    )
    keep(
      listenOpenTab((event) => {
        if (live && event.key === owner.current) onOpenTab?.(event.url, event.private)
      }),
    )
    keep(
      listenBrowserPasskey((notice) => {
        if (live && notice.key === owner.current) setPasskeyNotice(true)
      }),
    )
    return () => {
      live = false
      for (const stop of stops) stop()
    }
  }, [onOpenTab])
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
              ...(tabId ? { tab: tabId } : {}),
              ...(privateRef.current ? { private: true } : {}),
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
        setVisits([])
        setHighlight(-1)
        input.current?.blur()
        setReady(true)
      } catch (cause) {
        fail(key, cause)
      } finally {
        opening.current = false
      }
    },
    [engine, fail, onAttach, report, resolveAddress, tabId],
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
        if (originOf(current.current) !== originOf(observed.url)) setPermission(null)
        const key = owner.current
        if (key) void loadPermissions(key).then(setRemembered)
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
                previous.canGoForward === observed.canGoForward &&
                previous.storeBack === observed.storeBack &&
                previous.storeForward === observed.storeForward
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
    if (!key) return
    if (kind === "back" && page && !page.canGoBack && page.storeBack) {
      void travel("back")
      return
    }
    if (kind === "forward" && page && !page.canGoForward && page.storeForward) {
      void travel("forward")
      return
    }
    void previewPane(key, { kind }).catch((cause) => {
      if (owner.current !== key) return
      if (kind === "openInBrowser") setError(browserFailureMessage(cause))
      else fail(key, cause)
    })
  }
  async function travel(direction: "back" | "forward") {
    const key = owner.current
    if (!key) return
    const url = await travelHistory(key, direction)
    if (!url || owner.current !== key) return
    await previewPane(key, { kind: "navigate", url })
  }
  async function lookup(value: string) {
    const key = owner.current
    const query = value.trim()
    if (!key || !query) {
      setVisits([])
      setHighlight(-1)
      return
    }
    const found = await searchHistory(key, query)
    if (owner.current !== key || !editing.current) return
    setVisits(found?.visits ?? [])
    setOmitted(found?.omitted ?? 0)
    setHighlight(-1)
  }
  function leavePage() {
    setDownloads([])
    setRemembered([])
    setPermission(null)
    setVisits([])
    setOmitted(0)
    setHighlight(-1)
  }
  function togglePrivate() {
    if (!privateRef.current && current.current && onOpenTab) {
      onOpenTab("", true)
      return
    }
    const leaving = privateRef.current
    const next = !leaving
    privateRef.current = next
    setPriv(next)
    onPrivateChange?.(next)
    const key = owner.current
    const url = current.current
    if (!key || !native.current) return
    leavePage()
    if (leaving) {
      void (async () => {
        await previewPane(key, { kind: "close" })
        if (owner.current !== key) return
        native.current = false
        current.current = ""
        resume.current = ""
        favicon.current = null
        title.current = null
        audible.current = false
        setDraft("")
        setPage(null)
        onLocationChange({ url: "", favicon: null, title: null, audible: false })
      })()
      return
    }
    if (!url) return
    void (async () => {
      await previewPane(key, { kind: "close" })
      if (owner.current !== key) return
      native.current = false
      await visit(url)
    })()
  }
  async function refreshDownloads(key: string) {
    setDownloads(await loadDownloads(key))
  }
  async function refreshPermissions(key: string) {
    setRemembered(await loadPermissions(key))
  }
  return (
    <section
      className={["workspace-browser", className].filter(Boolean).join(" ")}
      {...region}
      hidden={!active}
    >
      <div
        className="workspace-browser-toolbar"
        onContextMenu={(event) => {
          if (event.target instanceof HTMLInputElement) return
          event.preventDefault()
          const key = owner.current
          if (key) void showBrowserMenu(key)
        }}
      >
        <IconButton
          icon="back"
          label="Back"
          disabled={!page?.canGoBack && !page?.storeBack}
          onClick={() => command("back")}
        />
        <IconButton
          icon="forward"
          label="Forward"
          disabled={!page?.canGoForward && !page?.storeForward}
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
            onChange={(event) => {
              const value = event.target.value
              setDraft(value)
              if (editing.current) void lookup(value)
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setVisits([])
                setDraft(current.current)
                input.current?.blur()
                return
              }
              if (event.key === "ArrowDown" && visits.length > 0) {
                event.preventDefault()
                setHighlight((at) => Math.min(at + 1, visits.length - 1))
              }
              if (event.key === "ArrowUp" && visits.length > 0) {
                event.preventDefault()
                setHighlight((at) => Math.max(at - 1, 0))
              }
              if (event.key === "Enter" && highlight >= 0 && visits[highlight]) {
                event.preventDefault()
                void visit(visits[highlight].url)
              }
            }}
          />
          <HistoryList
            visits={visits}
            omitted={omitted}
            active={highlight}
            onPick={(url) => void visit(url)}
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
        <IconButton
          icon="downloads"
          label="Downloads"
          aria-haspopup="dialog"
          onClick={() => {
            const key = owner.current
            setDownloadsOpen(true)
            if (key) void refreshDownloads(key)
          }}
        />
        <IconButton
          icon="privateBrowsing"
          label={priv ? "Leave private browsing" : "Private browsing"}
          aria-pressed={priv}
          className="workspace-browser-private"
          onClick={togglePrivate}
        />
      </div>
      {downloadsOpen ? (
        <DownloadList
          onClose={() => setDownloadsOpen(false)}
          rows={downloads}
          onOpen={(id) => {
            const key = owner.current
            if (key) void openDownload(key, id)
          }}
          onReveal={(id) => {
            const key = owner.current
            if (key) void revealDownload(key, id)
          }}
          onClear={(id) => {
            const key = owner.current
            if (!key) return
            void clearDownload(key, id).then(() => refreshDownloads(key))
          }}
          onClearAll={() => {
            const key = owner.current
            if (!key) return
            void clearDownload(key).then(() => refreshDownloads(key))
          }}
        />
      ) : null}
      {permission && permission.key === owner.current ? (
        <PermissionPrompt
          origin={permission.origin}
          prompt={permission.prompt}
          onAllow={() => {
            const key = owner.current
            const request = permission.request
            setPermission(null)
            if (!key) return
            void answerPermission(key, request, "allow").then(() =>
              refreshPermissions(key),
            )
          }}
          onDeny={() => {
            const key = owner.current
            const request = permission.request
            setPermission(null)
            if (!key) return
            void answerPermission(key, request, "deny").then(() =>
              refreshPermissions(key),
            )
          }}
        />
      ) : null}
      <PermissionMemory
        rows={remembered}
        onReset={() => {
          const key = owner.current
          if (!key) return
          void resetPermissions(key).then(() => refreshPermissions(key))
        }}
      />
      {passkeyNotice ? <PasskeyFallback onOpen={() => command("openInBrowser")} /> : null}
      {error && <p role="alert">{error}</p>}
      <div
        ref={slot}
        className="workspace-browser-page"
        onContextMenu={(event) => {
          event.preventDefault()
          const key = owner.current
          if (key) void showBrowserMenu(key)
        }}
      >
        {cover ? (
          <img alt="" className="workspace-browser-cover" src={cover} draggable={false} />
        ) : null}
      </div>
    </section>
  )
}
