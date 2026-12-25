import {
  useCallback,
  useImperativeHandle,
  useLayoutEffect,
  useReducer,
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
import type { HTMLAttributes, ReactNode } from "react"
import type { ChordEvent } from "../model/keyboard"
import { browserAddress } from "./browser-address"
import {
  answerPermission,
  clearDownload,
  leapHistory,
  listenDownloads,
  listenOpenTab,
  listenPageInput,
  listenPageRepaints,
  listenPermission,
  loadDownloads,
  loadPermissions,
  openDownload,
  resetPermissions,
  revealDownload,
  listHistory,
  searchHistory,
  showBrowserMenu,
  travelHistory,
  type DownloadRow,
  type PermissionAsk,
  type PermissionRow,
} from "./browser-everyday"
import { DownloadList } from "./browser-downloads"
import { BrowserMenu } from "./browser-menu"
import { ClearBrowsingDialog } from "./clear-browsing"
import { openSettings } from "../settings"
import { AddressBar, type AddressControls } from "./address-bar"
import { PermissionMemory, PermissionPrompt } from "./browser-permission"
import { BrowserNotices, NoticeShown } from "./browser-notices"
import { firstNotice, stepNotice } from "./model/browser-notice"
import { registerBrowserSurface } from "./browser-session"
import { usePageSwipe } from "./page-swipe"
import type { SwipeDirection } from "./model/page-swipe"
import {
  claimPage,
  closePage,
  releasePage,
  withdrawPage,
  type LivePage,
} from "./live-pages"
import { engineLabel, templateOf, useSearchEngine } from "./search-engine"
import { browserFailureMessage } from "./browser-failure"
import { browserPlace, browserViewport, type BrowserPlace } from "./browser-viewport"
import {
  coverImage,
  coverWork,
  holdsOverlay,
  liveCover,
  pageCover,
  pageHidden,
  stepCover,
  type PageCover,
  type PageCoverEvent,
} from "./page-cover"
import { holdOverlays, listenOverlays } from "./overlay-hold"
import { followSiteZoom, rememberZoom, sameOrigin, zoomOf } from "./page-zoom"
import { browserFavicons } from "./favicon-cache"
import type { BrowserBar, BrowserLocation } from "./browser-view"
import { noReads, stepReads, type ReadCause } from "./model/page-reads"
import { noTint, stepTint } from "./model/page-tint"
import { pageTintProps } from "./page-tint-props"
import "./browser-view.css"

/** What the window may ask of a mounted browser without reaching into it. */
export interface BrowserControls {
  /** Puts the caret in the address bar with the address selected, as ⌘L does in a browser. */
  focusAddress(): void
  takePicture?(): void
  prepareCover?(): void
}

export type BrowserPicture = { url: string; image: string }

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

type CoverRect = { left: number; top: number; width: number; height: number }

function PageCoverImage({
  cover,
  rect,
  onPainted,
  onFailed,
}: {
  cover: PageCover
  rect: CoverRect | null
  onPainted: (ask: number) => void
  onFailed: (ask: number) => void
}) {
  const image = coverImage(cover)
  if (!image) return null
  const ask = cover.ask
  return (
    <img
      key={ask}
      alt=""
      data-cover="browser-page"
      data-page-hidden={pageHidden(cover) || undefined}
      className="workspace-browser-cover"
      src={image}
      draggable={false}
      style={rect ?? undefined}
      onError={() => onFailed(ask)}
      onLoad={(event) => {
        if (cover.kind !== "painting") return
        void event.currentTarget
          .decode()
          .catch(() => undefined)
          .then(() =>
            requestAnimationFrame(() => requestAnimationFrame(() => onPainted(ask))),
          )
      }}
    />
  )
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
  takes = tabId,
  peek,
  trailing,
  bar,
  privateTab = false,
  onOpenTab,
  onOpenPreview,
  onPagePress,
  onPageKey,
  onPrivateChange,
  onOpenHistory,
  onAsk,
  pageAsk,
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
  takes?: string
  peek?: string
  trailing?: ReactNode
  bar?: BrowserBar
  privateTab?: boolean
  onOpenTab?: (url: string, priv?: boolean) => void
  onOpenPreview?: (url: string, priv: boolean) => void
  onPagePress?: () => void
  onPageKey?: (press: ChordEvent) => boolean
  onPrivateChange?: (priv: boolean) => void
  onOpenHistory?: () => void
  onAsk?: (query: string) => void
  pageAsk?: ReactNode
}) {
  const [draft, setDraft] = useState(initialUrl)
  const [page, setPage] = useState<BrowserPage | null>(null)
  const [reloads, setReloads] = useState(0)
  const [notice, noticeStep] = useReducer(stepNotice, initialError, firstNotice)
  const [ready, setReady] = useState(false)
  const [downloadsOpen, setDownloadsOpen] = useState(false)
  const [clearOpen, setClearOpen] = useState(false)
  const [zoom, setZoom] = useState(1)
  const zoomRef = useRef(1)
  const zoomedOn = useRef("")
  const followZoom = useCallback(async (key: string, url: string) => {
    const keep = privateRef.current && sameOrigin(zoomedOn.current, url)
    zoomedOn.current = url
    if (keep) return
    const factor = zoomOf(url)
    setZoom(factor)
    if (factor === zoomRef.current) return
    zoomRef.current = factor
    await previewPane(key, { kind: "zoom", factor }).catch(() => undefined)
  }, [])
  const [downloads, setDownloads] = useState<DownloadRow[]>([])
  const [permission, setPermission] = useState<PermissionAsk | null>(null)
  const pending = useRef<PermissionAsk | null>(null)
  useLayoutEffect(() => {
    pending.current = permission
  }, [permission])
  const replayed = useRef<{ takes: string; page: LivePage } | null>(null)
  const [remembered, setRemembered] = useState<PermissionRow[]>([])
  const answersFor = useRef<string | null>(null)
  const [label, setLabel] = useState<{ title: string | null; favicon: string | null }>({
    title: null,
    favicon: null,
  })
  const [tint, tintStep] = useReducer(stepTint, noTint)
  const [priv, setPriv] = useState(privateTab)
  const privateRef = useRef(privateTab)
  const slot = useRef<HTMLDivElement>(null)
  const address = useRef<AddressControls>(null)
  const owner = useRef<string | null>(null)
  const native = useRef(false)
  const navigation = useRef(0)
  const opening = useRef(false)
  const current = useRef("")
  const favicon = useRef<string | null>(null)
  const title = useRef<string | null>(null)
  const audible = useRef(false)
  const asked = useRef(0)
  const coverRef = useRef<PageCover>(liveCover)
  const overlaysOver = useRef<readonly Element[]>([])
  const [cover, setCover] = useState<PageCover>(liveCover)
  const [coverRect, setCoverRect] = useState<CoverRect | null>(null)
  const coverIssued = useRef(new Set<string>())
  const placed = useRef("")
  const [popupOpen, setPopupOpen] = useState(false)
  const sheet = useRef(false)
  useLayoutEffect(() => {
    sheet.current = popupOpen
  }, [popupOpen])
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
  const pressListener = useRef(onPagePress)
  const keyListener = useRef(onPageKey)
  const readSoon = useRef<(() => void) | null>(null)
  useLayoutEffect(() => {
    pressListener.current = onPagePress
    keyListener.current = onPageKey
  }, [onPagePress, onPageKey])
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
    pictureListener.current?.({ url: page.url, image: page.snapshot })
  }, [])
  const coverStep = useCallback(
    (event: PageCoverEvent) => {
      const previous = coverRef.current
      const next = stepCover(previous, event)
      if (next === previous) return
      coverRef.current = next
      setCover(next)
      const key = owner.current
      if (key) holdOverlays(key, holdsOverlay(next) ? overlaysOver.current : [])
      if (next.kind === "painting" && previous.kind !== "painting" && slot.current) {
        const at = slot.current.getBoundingClientRect()
        const zoom = Number(document.documentElement.dataset.zoom ?? 1)
        const bounds = placed.current
          ? (JSON.parse(placed.current) as CoverRect | null)
          : null
        setCoverRect(
          bounds
            ? {
                left: bounds.left / zoom - at.left,
                top: bounds.top / zoom - at.top,
                width: bounds.width / zoom,
                height: bounds.height / zoom,
              }
            : null,
        )
        const ask = next.ask
        setTimeout(() => coverStep({ kind: "failed", ask }), pageCover.askMs)
      }
      const work = coverWork(next)
      if (!key || work.kind === "none") return
      const issued =
        work.kind === "snapshot"
          ? `${work.kind}:${work.ask}`
          : `${work.kind}:${work.ask}:${work.tries}`
      if (coverIssued.current.has(issued)) return
      coverIssued.current.add(issued)
      if (work.kind === "snapshot") {
        const generation = navigation.current
        let settled = false
        const timer = setTimeout(() => {
          if (settled) return
          settled = true
          coverStep({ kind: "failed", ask: work.ask })
        }, pageCover.askMs)
        void previewPane(key, { kind: "snapshot", full: true })
          .catch(() => null)
          .then((page) => {
            clearTimeout(timer)
            if (settled || owner.current !== key) return
            settled = true
            if (page?.snapshot && page.url === current.current)
              coverStep({
                kind: "pictured",
                ask: work.ask,
                generation,
                image: page.snapshot,
                now: now(),
              })
            else coverStep({ kind: "failed", ask: work.ask })
          })
        return
      }
      const refused = () => {
        placed.current = ""
        setTimeout(() => {
          if (owner.current === key)
            coverStep({
              kind: "refused",
              work: work.kind,
              ask: work.ask,
              tries: work.tries,
            })
        }, pageCover.retryMs)
      }
      if (work.kind === "hide") {
        placed.current = JSON.stringify(null)
        void previewPane(key, { kind: "place", bounds: null }).then(() => {
          if (owner.current === key) coverStep({ kind: "hidden", ask: work.ask })
        }, refused)
        return
      }
      const bounds =
        visible.current && slot.current ? browserViewport(slot.current) : null
      placed.current = JSON.stringify(bounds)
      void previewPane(key, { kind: "place", bounds }).then(() => {
        if (owner.current === key)
          coverStep({ kind: "shown", ask: work.ask, generation: navigation.current })
      }, refused)
    },
    [now],
  )
  const resetCover = useCallback(() => {
    coverIssued.current.clear()
    const key = owner.current
    if (key) holdOverlays(key, [])
    overlaysOver.current = []
    coverRef.current = stepCover(coverRef.current, { kind: "reset" })
    setCover(coverRef.current)
  }, [])
  const overlayCheck = useCallback(
    (place: BrowserPlace | null, generation: number) => {
      overlaysOver.current = place?.kind === "overlay" ? place.over : []
      coverStep({ kind: "over", over: place?.kind === "overlay", generation, now: now() })
      const key = owner.current
      if (key)
        holdOverlays(key, holdsOverlay(coverRef.current) ? overlaysOver.current : [])
    },
    [coverStep, now],
  )
  const checkOverlay = useCallback(() => {
    if (!slot.current || !native.current || !visible.current || opening.current) return
    overlayCheck(browserPlace(slot.current), navigation.current)
  }, [overlayCheck])
  useLayoutEffect(() => listenOverlays(checkOverlay), [checkOverlay])
  useLayoutEffect(
    () =>
      followSiteZoom((site) => {
        const key = owner.current
        if (!key || !native.current || privateRef.current) return
        if (sameOrigin(site, current.current)) void followZoom(key, current.current)
      }),
    [followZoom],
  )
  const report = useCallback(
    (url: string) => {
      setLabel({ title: title.current, favicon: favicon.current })
      onLocationChange({
        url,
        favicon: favicon.current,
        title: title.current,
        audible: audible.current,
      })
    },
    [onLocationChange],
  )
  const prepareCover = useCallback(() => {
    if (!native.current || !visible.current || opening.current) return
    coverStep({ kind: "prepare", generation: navigation.current })
  }, [coverStep])
  useImperativeHandle(
    controlRef,
    () => ({
      focusAddress() {
        address.current?.edit()
      },
      takePicture() {
        void takePicture()
      },
      prepareCover,
    }),
    [prepareCover, takePicture],
  )
  useLayoutEffect(() => {
    const again = replayed.current?.takes === takes ? replayed.current : null
    replayed.current = null
    const handed = again?.page ?? (takes ? claimPage(takes) : null)
    const key = handed?.key ?? crypto.randomUUID()
    owner.current = key
    if (handed) {
      noticeStep({ kind: "viewHanded" })
      native.current = true
      current.current = handed.url
      resume.current = ""
      title.current = handed.title
      favicon.current = handed.favicon
      audible.current = handed.audible
      zoomRef.current = 1
      zoomedOn.current = ""
      setDraft(handed.url)
      report(handed.url)
      onAttach(visible.current)
      if (tabId) void previewPane(key, { kind: "adopt", tab: tabId }).catch(() => null)
      void followZoom(key, handed.url)
      setPermission(handed.permission)
      setPopupOpen(handed.popupOpen)
      pending.current = handed.permission
      sheet.current = handed.popupOpen
      void loadPermissions(key).then((rows) => {
        if (owner.current === key) setRemembered(rows)
      })
      setReady(true)
    }
    return () => {
      holdOverlays(key, [])
      const live = native.current && !opening.current && current.current !== ""
      resume.current = current.current || resume.current
      owner.current = null
      native.current = false
      onDetach()
      goneListener.current?.()
      const page = {
        key,
        url: current.current,
        title: title.current,
        favicon: favicon.current,
        audible: audible.current,
        permission: pending.current,
        popupOpen: sheet.current,
      }
      if (peek && live) releasePage(peek, page)
      else if (takes && live) {
        const left = { takes, page }
        replayed.current = left
        queueMicrotask(() => {
          if (replayed.current !== left) return
          replayed.current = null
          void closePage(key)
        })
      } else {
        if (peek) withdrawPage(peek)
        void closePage(key)
      }
    }
  }, [followZoom, onAttach, onDetach, peek, report, tabId, takes])
  const swipe = usePageSwipe({
    key: () =>
      native.current && visible.current && !opening.current ? owner.current : null,
    can: () => ({
      back: page?.canGoBack === true,
      forward: page?.canGoForward === true,
    }),
    go: ({ direction, steps, page: to }) => {
      const key = owner.current
      if (!key) return
      void (to
        ? leapHistory(key, direction, steps, to.url)
        : travelHistory(key, direction))
    },
    takeKeyboard: (key) => {
      void previewPane(key, { kind: "yield" }).catch(() => undefined)
    },
  })
  const { close: closeSwipe, pageMoved: swipeMoved } = swipe
  const visitRef = useRef<(text: string) => Promise<void>>(async () => {})
  const session = useRef({
    close: async () => {
      const key = owner.current
      if (!key || !native.current) return
      await closePage(key)
      native.current = false
      navigation.current++
      tintStep({ kind: "gone" })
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
        if (live && notice.key === owner.current)
          noticeStep({ kind: "said", message: notice.message })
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
        if (!live || event.key !== owner.current) return
        if (!event.preview) onOpenTab?.(event.url, event.private)
        else if (!visible.current) return
        else if (onOpenPreview) onOpenPreview(event.url, event.private)
        else void visitRef.current(event.url)
      }),
    )
    keep(
      listenPageInput(({ key, press }) => {
        if (!live || key !== owner.current || !visible.current) return
        if (!press) return pressListener.current?.()
        if (keyListener.current?.(press))
          void previewPane(key, { kind: "yield" }).catch(() => undefined)
      }),
    )
    keep(
      listenPageRepaints((key) => {
        if (live && key === owner.current) readSoon.current?.()
      }),
    )
    keep(
      listenBrowserPasskey((notice) => {
        if (live && notice.key === owner.current)
          noticeStep({ kind: "passkeyAsked", asks: notice.asks })
      }),
    )
    return () => {
      live = false
      for (const stop of stops) stop()
    }
  }, [onOpenPreview, onOpenTab])
  const fail = useCallback(
    (key: string, cause: unknown) => {
      if (owner.current !== key) return
      owner.current = null
      onFailure(cause)
    },
    [onFailure],
  )
  const siteChanged = useCallback((from: string, to: string) => {
    answersFor.current = null
    if (originOf(from) === originOf(to)) return
    setPermission(null)
    setRemembered([])
  }, [])
  const readAnswers = useCallback((key: string, to: string) => {
    if (answersFor.current === to) return
    answersFor.current = to
    void loadPermissions(key).then((rows) => {
      if (owner.current === key && current.current === to) setRemembered(rows)
    })
  }, [])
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
        if (owner.current === key)
          noticeStep({ kind: "said", message: browserFailureMessage(cause) })
        opening.current = false
        return
      }
      try {
        if (owner.current !== key) return
        navigation.current++
        closeSwipe()
        noticeStep({ kind: "left" })
        const creating = !native.current
        if (creating) noticeStep({ kind: "viewMade" })
        const page = !creating
          ? await previewPane(key, { kind: "navigate", url })
          : await previewPane(key, {
              kind: "show",
              url,
              bounds: visible.current ? browserViewport(slot.current) : null,
              ...(tabId ? { tab: tabId } : {}),
              ...(privateRef.current ? { private: true } : {}),
            })
        if (owner.current === key && page?.blocked)
          noticeStep({ kind: "said", message: page.blocked })
        if (owner.current !== key) {
          await closePage(key)
          return
        }
        native.current = true
        const from = current.current
        current.current = url
        siteChanged(from, url)
        favicon.current = browserFavicons.lookup(url)
        title.current = null
        audible.current = false
        report(url)
        if (creating) onAttach(visible.current)
        if (creating) {
          zoomRef.current = 1
          zoomedOn.current = ""
        }
        await followZoom(key, url)
        if (!visible.current) await previewPane(key, { kind: "place", bounds: null })
        setReady(true)
      } catch (cause) {
        fail(key, cause)
      } finally {
        opening.current = false
      }
    },
    [
      closeSwipe,
      engine,
      fail,
      followZoom,
      onAttach,
      report,
      resolveAddress,
      siteChanged,
      tabId,
    ],
  )
  visitRef.current = visit
  const observe = useCallback(
    (observed: BrowserPage, cause: ReadCause): boolean => {
      tintStep({
        kind: "read",
        url: observed.url,
        color: observed.color ?? null,
        cause,
      })
      if (
        !observed.url ||
        observed.url === "about:blank" ||
        observed.url.startsWith("data:") ||
        observed.url.startsWith("blob:")
      ) {
        noticeStep({ kind: "read", moved: false, asks: observed.passkeyAsks })
        return false
      }
      const moved = current.current !== observed.url
      noticeStep({ kind: "read", moved, asks: observed.passkeyAsks })
      const icon = observed.faviconSettled
        ? observed.favicon
        : moved
          ? browserFavicons.lookup(observed.url)
          : favicon.current
      const named = observed.title ?? (cause === "page" && !moved ? title.current : null)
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
        navigation.current++
        swipeMoved()
        coverStep({ kind: "moved", generation: navigation.current })
        const key = owner.current
        siteChanged(current.current, observed.url)
        if (key) void followZoom(key, observed.url)
      }
      current.current = observed.url
      if (owner.current) readAnswers(owner.current, observed.url)
      setDraft(observed.url)
      return moved
    },
    [coverStep, followZoom, readAnswers, report, siteChanged, swipeMoved],
  )
  useLayoutEffect(() => {
    visible.current = active
    const key = owner.current
    if (!key) return
    if (!active) {
      closeSwipe()
      resetCover()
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
            observe(observed, "clock")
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
      } else address.current?.edit()
    }
    if (!ready) return
    let stopped = false
    let timer: ReturnType<typeof setTimeout>
    let ticksUntilRead = 0
    let ticksUntilPicture = settleTicks
    let reads = noReads
    placed.current = ""
    const readPage = async (cause: ReadCause) => {
      if (stopped || !native.current || !visible.current || owner.current !== key) return
      const generation = navigation.current
      try {
        const observed = await previewPane(key, {
          kind: cause === "page" ? "glance" : "read",
        })
        if (
          !observed ||
          stopped ||
          opening.current ||
          generation !== navigation.current ||
          owner.current !== key
        )
          return
        setPage((previous) =>
          previous?.url === observed.url &&
          previous.canGoBack === observed.canGoBack &&
          previous.canGoForward === observed.canGoForward
            ? previous
            : observed,
        )
        if (observe(observed, cause)) ticksUntilPicture = settleTicks
      } catch (failure) {
        if (!stopped && navigation.current === generation) fail(key, failure)
      }
    }
    const askRead = async (cause: ReadCause) => {
      const waiting = reads.running !== null
      reads = stepReads(reads, { kind: "asked", cause })
      if (waiting) return
      while (reads.running !== null) {
        await readPage(reads.running)
        reads = stepReads(reads, { kind: "answered" })
      }
    }
    readSoon.current = () => void askRead("page")
    const tick = async () => {
      if (stopped || owner.current !== key) return
      if (native.current && slot.current) {
        const generation = navigation.current
        try {
          const place = visible.current ? browserPlace(slot.current) : null
          const bounds = place?.kind === "shown" ? place.bounds : null
          overlayCheck(place, generation)
          const following =
            coverRef.current.kind === "live" || coverRef.current.kind === "asking"
          if (following && place?.kind !== "overlay") {
            const geometry = JSON.stringify(bounds)
            if (geometry !== placed.current) {
              placed.current = geometry
              await previewPane(key, { kind: "place", bounds })
            }
          }
          if (bounds && coverRef.current.kind === "live" && ticksUntilPicture-- <= 0) {
            ticksUntilPicture = refreshTicks
            void takePicture()
          }
          if (visible.current && ticksUntilRead-- <= 0 && owner.current === key) {
            ticksUntilRead = 7
            void askRead("clock")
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
      readSoon.current = null
      clearTimeout(timer)
    }
  }, [
    active,
    closeSwipe,
    coverStep,
    fail,
    ready,
    now,
    observe,
    overlayCheck,
    resetCover,
    takePicture,
    visit,
  ])
  function travel(direction: SwipeDirection) {
    if (owner.current) void travelHistory(owner.current, direction)
  }
  function command(kind: "reload" | "openInBrowser") {
    const key = owner.current
    if (!key) return
    if (kind === "reload") setReloads((times) => times + 1)
    void previewPane(key, { kind }).catch((cause) => {
      if (owner.current !== key) return
      if (kind === "openInBrowser")
        noticeStep({ kind: "said", message: browserFailureMessage(cause) })
      else fail(key, cause)
    })
  }
  function leavePage() {
    setDownloads([])
    setRemembered([])
    setPermission(null)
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
      navigation.current++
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
        tintStep({ kind: "gone" })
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
  function openDownloads() {
    const key = owner.current
    setDownloadsOpen(true)
    if (key) void refreshDownloads(key)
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
        {...pageTintProps(tint)}
        {...bar}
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
          className="workspace-browser-travel"
          disabled={!page?.canGoBack}
          onClick={() => travel("back")}
        />
        <IconButton
          icon="forward"
          label="Forward"
          className="workspace-browser-travel"
          disabled={!page?.canGoForward}
          onClick={() => travel("forward")}
        />
        <IconButton
          icon={<RotateCw />}
          label="Reload"
          className="workspace-browser-travel"
          disabled={!ready}
          onClick={() => command("reload")}
        />
        <AddressBar
          controlRef={address}
          url={draft}
          title={label.title}
          favicon={label.favicon}
          template={templateOf(engine)}
          engine={engineLabel(engine)}
          placeholder={
            cloud
              ? "Search or enter a web or cloud localhost address"
              : "Search or enter a web address"
          }
          find={async (query) => {
            const key = owner.current
            if (!key) return []
            if (!query)
              return privateRef.current ? [] : ((await listHistory(""))?.rows ?? [])
            return (await searchHistory(key, query))?.visits ?? []
          }}
          onGo={(url) => void visit(url)}
          {...(onAsk ? { onAsk } : {})}
          onPrepare={prepareCover}
        >
          <span className="workspace-browser-actions">
            {popupOpen ? (
              <IconButton
                icon="close"
                label="Close sign-in"
                className="workspace-browser-kept"
                onClick={() => {
                  const key = owner.current
                  if (key) void previewPane(key, { kind: "closePopup" })
                }}
              />
            ) : null}
            {peek ? null : (
              <>
                <IconButton
                  icon="downloads"
                  label="Downloads"
                  aria-haspopup="dialog"
                  onPointerEnter={prepareCover}
                  onClick={openDownloads}
                />
                <IconButton
                  icon="privateBrowsing"
                  label={priv ? "Leave private browsing" : "Private browsing"}
                  aria-pressed={priv}
                  className="workspace-browser-private"
                  onClick={togglePrivate}
                />
              </>
            )}
          </span>
        </AddressBar>
        {peek ? null : (
          <BrowserMenu
            ready={ready}
            zoom={zoom}
            onPrepare={prepareCover}
            onZoom={(factor) => {
              if (!privateRef.current) rememberZoom(current.current, factor)
              const key = owner.current
              zoomRef.current = factor
              setZoom(factor)
              if (key && native.current) void previewPane(key, { kind: "zoom", factor })
            }}
            onReload={() => command("reload")}
            onForward={() => travel("forward")}
            canGoForward={page?.canGoForward === true}
            onPrint={() => {
              const key = owner.current
              if (key && native.current) void previewPane(key, { kind: "print" })
            }}
            onDownloads={openDownloads}
            private={priv}
            onPrivate={togglePrivate}
            {...(onOpenHistory ? { onHistory: onOpenHistory } : {})}
            onClearData={() => setClearOpen(true)}
            onOpenInBrowser={() => command("openInBrowser")}
            onSettings={() => openSettings("browser")}
          />
        )}
        {trailing}
      </div>
      {clearOpen ? <ClearBrowsingDialog onClose={() => setClearOpen(false)} /> : null}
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
      <BrowserNotices tint={tint}>
        {permission && permission.key === owner.current ? (
          <PermissionPrompt
            key={permission.request}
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
        {pageAsk}
        <NoticeShown
          notice={notice.shown}
          onOpenInBrowser={() => command("openInBrowser")}
          onClose={() => noticeStep({ kind: "closed" })}
        />
        <PermissionMemory
          key={`${originOf(draft)} ${reloads}`}
          rows={remembered}
          onReset={() => {
            const key = owner.current
            if (!key) return
            void resetPermissions(key).then(() => refreshPermissions(key))
          }}
        />
      </BrowserNotices>
      <div
        ref={slot}
        className="workspace-browser-page"
        onContextMenu={(event) => {
          event.preventDefault()
          const key = owner.current
          if (key) void showBrowserMenu(key)
        }}
      >
        <PageCoverImage
          cover={cover}
          rect={coverRect}
          onPainted={(ask) => coverStep({ kind: "painted", ask })}
          onFailed={(ask) => coverStep({ kind: "failed", ask })}
        />
        {swipe.layer}
      </div>
    </section>
  )
}
