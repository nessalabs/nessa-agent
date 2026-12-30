import {
  useCallback,
  useEffect,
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
  type PopupWindow,
} from "../../host/window"
import type { PageUse } from "./browser-residency"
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
import { BookmarkButton, type BookmarkControls } from "./bookmark-button"
import { isLoopback } from "./browser-forwards"
import { BrowserMenu, type BrowserMenuControls } from "./browser-menu"
import { ClearBrowsingDialog } from "./clear-browsing"
import { openSettings } from "../settings"
import { AddressBar, type AddressControls } from "./address-bar"
import { PermissionMemory, PermissionPrompt } from "./browser-permission"
import { BrowserNotices, NoticeShown } from "./browser-notices"
import { firstNotice, stepNotice } from "./model/browser-notice"
import { useBrowserRuntime } from "./browser-runtime"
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
import { browserPlace, browserViewport } from "./browser-viewport"
import { PageCoverImage } from "./page-cover-image"
import { usePageCover, type CoveredView } from "./use-page-cover"
import { PopupWindowFrame } from "./popup-window"
import { sameOrigin } from "./page-zoom"
import { browserFavicons } from "./favicon-cache"
import type { BrowserBar, BrowserLocation } from "./browser-view"
import { noReads, stepReads, type ReadCause } from "./model/page-reads"
import { leftPageMs, leftPageOf, tintOfLeft, type LeftPage } from "./model/left-page"
import { stepTint } from "./model/page-tint"
import { pageTintProps } from "./page-tint-props"
import "./browser-view.css"

export interface BrowserControls {
  focusAddress(): void
  bookmark?(): void
  takePicture?(): void
  prepareCover?(): void
  leave?(): Promise<boolean>
}

export type BrowserPicture = { url: string; image: string }

const settleTicks = 12
const refreshTicks = 150
const hiddenReadMs = 1_000
const settledReadMs = 5_000
const readsUntilSettled = 30

function originOf(url: string): string {
  try {
    return new URL(url).origin
  } catch {
    return ""
  }
}

export function BrowserSurface({
  active,
  initialUrl,
  onLocationChange,
  onPicture,
  onPageGone,
  onAttach,
  onUse,
  onFailure,
  onDetach,
  left,
  leaveRef,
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
  onOpenBookmarks,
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
  onUse: (use: PageUse) => void
  onDetach: () => void
  left: () => LeftPage | null
  leaveRef: Ref<() => Promise<LeftPage | null>>
  onFailure: (cause: unknown, unseen: boolean) => void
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
  onOpenBookmarks?: () => void
  onAsk?: (query: string) => void
  pageAsk?: ReactNode
}) {
  const browserRuntime = useBrowserRuntime()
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
  const followZoom = useCallback(
    async (key: string, url: string) => {
      const keep = privateRef.current && sameOrigin(zoomedOn.current, url)
      zoomedOn.current = url
      if (keep) return
      const factor = browserRuntime.zoom.of(url)
      setZoom(factor)
      if (factor === zoomRef.current) return
      zoomRef.current = factor
      await previewPane(key, { kind: "zoom", factor }).catch(() => undefined)
    },
    [browserRuntime.zoom],
  )
  const [downloads, setDownloads] = useState<DownloadRow[]>([])
  const [permission, setPermission] = useState<PermissionAsk | null>(null)
  const pending = useRef<PermissionAsk | null>(null)
  useLayoutEffect(() => {
    pending.current = permission
  }, [permission])
  const replayed = useRef<{ takes: string; page: LivePage } | null>(null)
  const [remembered, setRemembered] = useState<PermissionRow[]>([])
  const answersFor = useRef<string | null>(null)
  const ownPiece = useRef<string | null>(null)
  const [label, setLabel] = useState<{
    url: string
    title: string | null
    favicon: string | null
  }>({
    url: initialUrl,
    title: null,
    favicon: null,
  })
  const [tint, tintStep] = useReducer(stepTint, left, (of) => tintOfLeft(of()))
  const [behind, setBehind] = useState(left)
  const tintNow = useRef(tint)
  useLayoutEffect(() => {
    tintNow.current = tint
  }, [tint])
  const forget = useCallback(() => {
    tintStep({ kind: "gone" })
    setBehind(null)
  }, [])
  useEffect(() => {
    if (!behind) return
    const timer = setTimeout(() => setBehind(null), leftPageMs)
    return () => clearTimeout(timer)
  }, [behind])
  const [priv, setPriv] = useState(privateTab)
  const privateRef = useRef(privateTab)
  const leavingPrivate = useRef(false)
  const leavePrivate = useRef<() => Promise<void>>(async () => {})
  const slot = useRef<HTMLDivElement>(null)
  const address = useRef<AddressControls>(null)
  const bookmark = useRef<BookmarkControls>(null)
  const menu = useRef<BrowserMenuControls>(null)
  const owner = useRef<string | null>(null)
  const native = useRef(false)
  const navigation = useRef(0)
  const opening = useRef(false)
  const current = useRef("")
  const favicon = useRef<string | null>(null)
  const title = useRef<string | null>(null)
  const audible = useRef(false)
  const asked = useRef(0)
  const [popups, setPopups] = useState<readonly PopupWindow[]>([])
  const popupsNow = useRef(popups)
  useLayoutEffect(() => {
    popupsNow.current = popups
  }, [popups])
  const [engine] = useSearchEngine()
  const resume = useRef(initialUrl)
  const visible = useRef(active)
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
      page.url !== (ownPiece.current ?? current.current)
    )
      return
    pictureListener.current?.({ url: page.url, image: page.snapshot })
  }, [])
  useImperativeHandle(
    leaveRef,
    () => async () => {
      const key = owner.current
      const url = current.current
      const generation = navigation.current
      if (!key || !native.current || !url) return null
      const page = await previewPane(key, { kind: "snapshot", full: true }).catch(
        () => null,
      )
      if (generation !== navigation.current) return null
      return leftPageOf(url, page, tintNow.current)
    },
    [],
  )
  const [covered] = useState<CoveredView>(() => ({
    key: () => owner.current,
    shown: () => visible.current,
    settled: () => native.current && !opening.current,
    url: () => ownPiece.current ?? current.current,
    generation: () => navigation.current,
    snapshot: (key) => previewPane(key, { kind: "snapshot", full: true }),
    place: (key, bounds) => previewPane(key, { kind: "place", bounds }),
  }))
  const pageCover = usePageCover(slot, covered)
  const {
    step: coverStep,
    prepare: prepareCover,
    leave: leaveCover,
    follow: followSlot,
    replace: replacePage,
    reset: resetCover,
    uncovered,
  } = pageCover
  useLayoutEffect(
    () =>
      browserRuntime.zoom.follow((site) => {
        const key = owner.current
        if (!key || !native.current || privateRef.current) return
        if (sameOrigin(site, current.current)) void followZoom(key, current.current)
      }),
    [browserRuntime.zoom, followZoom],
  )
  const report = useCallback(
    (url: string) => {
      setLabel({ url, title: title.current, favicon: favicon.current })
      onLocationChange({
        url,
        favicon: favicon.current,
        title: title.current,
        audible: audible.current,
      })
    },
    [onLocationChange],
  )
  useImperativeHandle(
    controlRef,
    () => ({
      focusAddress() {
        const edit = () => address.current?.edit()
        if (menu.current) menu.current.leaveFor(edit)
        else edit()
      },
      bookmark() {
        bookmark.current?.open()
      },
      takePicture() {
        void takePicture()
      },
      prepareCover,
      leave: async () => {
        const alone = () => popupsNow.current.length === 0
        return alone() && (await leaveCover()) && alone()
      },
    }),
    [leaveCover, prepareCover, takePicture],
  )
  useEffect(
    () => browserRuntime.keyboard.follow(() => (native.current ? owner.current : null)),
    [browserRuntime.keyboard],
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
      ownPiece.current = null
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
      setPopups(handed.popups)
      pending.current = handed.permission
      popupsNow.current = handed.popups
      void loadPermissions(key).then((rows) => {
        if (owner.current === key) setRemembered(rows)
      })
      setReady(true)
    }
    return () => {
      browserRuntime.overlays.hold(key, [])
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
        popups: popupsNow.current,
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
  }, [
    browserRuntime.overlays,
    followZoom,
    onAttach,
    onDetach,
    peek,
    report,
    tabId,
    takes,
  ])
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
      forget()
      const key = owner.current
      if (!key || !native.current) return
      await closePage(key)
      native.current = false
      navigation.current++
      onUse({ memory: null, audible: false })
      forget()
    },
    reopen: async () => {
      const url = current.current || resume.current
      if (url) await visitRef.current(url)
    },
  })
  useLayoutEffect(
    () => browserRuntime.session.register(session.current),
    [browserRuntime.session],
  )
  useLayoutEffect(() => {
    let live = true
    let stop = () => {}
    void Promise.all([
      listenBrowserPopup((popup) => {
        if (live && popup.key === owner.current) setPopups(popup.open)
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
  const unseen = useRef(false)
  const fail = useCallback(
    (key: string, cause: unknown) => {
      if (owner.current !== key) return
      owner.current = null
      onFailure(cause, unseen.current)
    },
    [onFailure],
  )
  const siteChanged = useCallback((from: string, to: string) => {
    answersFor.current = null
    if (originOf(from) === originOf(to)) return
    setPermission(null)
    setRemembered((rows) => (rows.length ? [] : rows))
  }, [])
  const readAnswers = useCallback((key: string, to: string) => {
    if (answersFor.current === to) return
    answersFor.current = to
    void loadPermissions(key).then((rows) => {
      if (owner.current === key && answersFor.current === to) setRemembered(rows)
    })
  }, [])
  const open = useCallback(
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
        unseen.current = !visible.current
        closeSwipe()
        noticeStep({ kind: "left" })
        const creating = !native.current
        if (!creating) setBehind(null)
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
        ownPiece.current = null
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
  const visit = useCallback(
    async (text: string) => {
      await open(text)
      if (!opening.current && leavingPrivate.current) await leavePrivate.current()
    },
    [open],
  )
  visitRef.current = visit
  const observe = useCallback(
    (observed: BrowserPage, cause: ReadCause): boolean => {
      onUse({ memory: observed.memory ?? null, audible: observed.audible })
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
        ownPiece.current = observed.url || null
        siteChanged(current.current, observed.url)
        return false
      }
      ownPiece.current = null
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
        if (observed.faviconSettled)
          browserFavicons.remember(observed.url, icon, privateRef.current)
        favicon.current = icon
        title.current = named
        audible.current = observed.audible
        report(observed.url)
      }
      if (moved) {
        navigation.current++
        setBehind(null)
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
    [coverStep, followZoom, onUse, readAnswers, report, siteChanged, swipeMoved],
  )
  useLayoutEffect(() => {
    visible.current = active
    const key = owner.current
    if (!key) return
    if (!active) {
      unseen.current = true
      setBehind(null)
      closeSwipe()
      resetCover()
      if (native.current)
        void previewPane(key, { kind: "place", bounds: null }).catch((cause) => {
          if (!visible.current) fail(key, cause)
        })
      if (!ready) return
      let stopped = false
      let timer: ReturnType<typeof setTimeout>
      let reads = 0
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
        if (stopped || owner.current !== key) return
        reads = audible.current ? 0 : reads + 1
        timer = setTimeout(
          listen,
          reads < readsUntilSettled ? hiddenReadMs : settledReadMs,
        )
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
    replacePage()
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
        unseen.current = false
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
          const bounds = await followSlot(place)
          if (bounds && uncovered() && ticksUntilPicture-- <= 0) {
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
    followSlot,
    ready,
    observe,
    replacePage,
    resetCover,
    takePicture,
    uncovered,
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
  async function endPrivate() {
    const key = owner.current
    if (key && native.current) {
      navigation.current++
      await previewPane(key, { kind: "close" })
      if (owner.current !== null && owner.current !== key) return
      navigation.current++
      native.current = false
    }
    if (current.current || resume.current) {
      current.current = ""
      resume.current = ""
      favicon.current = null
      title.current = null
      audible.current = false
      onUse({ memory: null, audible: false })
      setDraft("")
      setPage(null)
      forget()
      onLocationChange({ url: "", favicon: null, title: null, audible: false })
    }
    if (!leavingPrivate.current) return
    leavingPrivate.current = false
    onPrivateChange?.(false)
  }
  leavePrivate.current = endPrivate
  function togglePrivate() {
    if (!privateRef.current && current.current && onOpenTab) {
      onOpenTab("", true)
      return
    }
    const leaving = privateRef.current
    privateRef.current = !leaving
    leavingPrivate.current = leaving
    setPriv(!leaving)
    if (native.current) leavePage()
    if (leaving) {
      forget()
      if (!opening.current) void endPrivate()
      return
    }
    onPrivateChange?.(true)
    const key = owner.current
    const url = current.current
    if (!key || !native.current || !url) return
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
  const openPopup = popups.at(-1)
  const here = draft === "" ? "" : label.url
  const lasting = cloud && isLoopback(here) ? "" : here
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
          className="workspace-browser-travel workspace-browser-reload"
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
            {peek ? null : (
              <>
                <BookmarkButton
                  controlRef={bookmark}
                  url={lasting}
                  title={label.title}
                  active={active}
                  standIn=".workspace-browser-more"
                  onPrepare={prepareCover}
                />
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
            controlRef={menu}
            url={here}
            bookmarkUrl={lasting}
            title={label.title}
            onBookmark={() => bookmark.current?.open()}
            onOpenUrl={(url) => void visit(url)}
            ready={ready}
            zoom={zoom}
            onPrepare={prepareCover}
            onZoom={(factor) => {
              if (!privateRef.current)
                browserRuntime.zoom.remember(current.current, factor)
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
            {...(onOpenBookmarks ? { onBookmarks: onOpenBookmarks } : {})}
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
      <BrowserNotices tint={tint} active={active}>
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
        {behind ? (
          <img
            alt=""
            data-cover="left-page"
            className="workspace-browser-cover"
            src={behind.image}
            draggable={false}
          />
        ) : null}
        <PageCoverImage {...pageCover} />
        {swipe.layer}
        {openPopup ? (
          <PopupWindowFrame
            key={openPopup.id}
            page={() => owner.current}
            popup={openPopup}
            active={active}
          />
        ) : null}
      </div>
    </section>
  )
}
