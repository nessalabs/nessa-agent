import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
  type ReactNode,
  type Ref,
} from "react"
import type { LeftPage } from "./model/left-page"
import type { ChordEvent } from "../model/keyboard"
import { BrowserForwards, type BrowserForwardSource } from "./browser-forwards"
import { BrowserBoundary } from "./browser-failure"
import type { ElementTarget } from "./element-target"
import { BrowserResidency, type PageUse } from "./browser-residency"
import { useBrowserRuntime } from "./browser-runtime"
import {
  BrowserSurface,
  type BrowserControls,
  type BrowserPicture,
} from "./browser-surface"

const residency = new BrowserResidency()
export type BrowserLocation = {
  url: string
  favicon: string | null
  title?: string | null
  audible?: boolean
  parked?: boolean
  cloud?: string
}
export type BrowserBar = Readonly<
  Record<`data-${string}`, string | number | boolean | undefined>
>
export type { BrowserControls, BrowserPicture }

export type BrowserProps = HTMLAttributes<HTMLElement> & {
  active?: boolean
  forwardSource?: BrowserForwardSource
  initialUrl?: string
  onLocationChange?: (location: BrowserLocation | null) => void
  onPicture?: (picture: BrowserPicture) => void
  onPageGone?: () => void
  controlRef?: Ref<BrowserControls>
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
  elementTarget?: ElementTarget
}

export function BrowserView({
  forwardSource,
  initialUrl,
  onLocationChange,
  onPicture,
  onPageGone,
  controlRef,
  tabId,
  takes,
  peek,
  trailing,
  bar,
  privateTab,
  onOpenTab,
  onOpenPreview,
  onPagePress,
  onPageKey,
  onPrivateChange,
  onOpenHistory,
  onOpenBookmarks,
  onAsk,
  pageAsk,
  elementTarget,
  active = true,
  ...region
}: BrowserProps) {
  const [owner, setOwner] = useState<{
    readonly source: BrowserForwardSource | undefined
    readonly generation: number
    readonly start?: { readonly url: string; readonly private: boolean }
  }>({ source: forwardSource, generation: 0 })
  if (owner.source !== forwardSource) {
    setOwner({ source: forwardSource, generation: owner.generation + 1 })
  }
  const start = owner.start ?? { url: initialUrl, private: privateTab === true }
  const turnPrivate = (url: string) => {
    const priv = !start.private
    setOwner({
      source: forwardSource,
      generation: owner.generation + 1,
      start: { url, private: priv },
    })
    if (!priv) onLocationChange?.({ url: "", favicon: null, title: null, audible: false })
    onPrivateChange?.(priv)
  }
  return (
    <BrowserBoundary
      key={owner.generation}
      {...region}
      hidden={!active}
      bar={bar}
      trailing={trailing}
    >
      {() => (
        <OwnedBrowser
          {...region}
          forwardSource={forwardSource}
          initialUrl={start.url}
          onLocationChange={onLocationChange}
          onPicture={onPicture}
          onPageGone={onPageGone}
          controlRef={controlRef}
          tabId={tabId}
          takes={takes}
          peek={peek}
          trailing={trailing}
          bar={bar}
          privateTab={start.private}
          onOpenTab={onOpenTab}
          onOpenPreview={onOpenPreview}
          onPagePress={onPagePress}
          onPageKey={onPageKey}
          onPrivate={turnPrivate}
          onOpenHistory={onOpenHistory}
          onOpenBookmarks={onOpenBookmarks}
          onAsk={onAsk}
          pageAsk={pageAsk}
          elementTarget={elementTarget}
          active={active}
        />
      )}
    </BrowserBoundary>
  )
}

function OwnedBrowser({
  active = true,
  initialUrl = "",
  onLocationChange,
  onPicture,
  onPageGone,
  forwardSource,
  controlRef,
  tabId,
  takes,
  peek,
  trailing,
  bar,
  privateTab,
  onOpenTab,
  onOpenPreview,
  onPagePress,
  onPageKey,
  onPrivate,
  onOpenHistory,
  onOpenBookmarks,
  onAsk,
  pageAsk,
  elementTarget,
  ...region
}: Omit<BrowserProps, "onPrivateChange"> & { onPrivate: (url: string) => void }) {
  const [disconnect, setDisconnect] = useState(0)
  const address = useRef(initialUrl)
  const generation = useRef(0)
  const forwards = useRef<BrowserForwards | null>(null)
  useLayoutEffect(() => {
    const owner = forwardSource
      ? new BrowserForwards(forwardSource, (port) => {
          if (!URL.canParse(address.current)) return
          const location = new URL(address.current)
          if (location.hostname !== "127.0.0.1" || Number(location.port || 80) !== port)
            return
          address.current = ""
          listener.current?.(null)
          generation.current++
          setDisconnect(generation.current)
        })
      : null
    forwards.current = owner
    return () => {
      owner?.close()
      forwards.current = null
    }
  }, [forwardSource])
  const resolveAddress = useCallback(
    async (url: string, stillMounted: () => boolean) => {
      const owner = forwards.current
      const resolved = owner ? await owner.resolve(url) : url
      if (!stillMounted()) throw Error("Browser view closed")
      if (
        generation.current !== disconnect ||
        forwards.current !== owner ||
        owner?.isDisconnected(resolved)
      )
        throw Error(
          "Cloud connection closed. Enter the cloud localhost address to reconnect.",
        )
      address.current = resolved
      return resolved
    },
    [disconnect],
  )
  const listener = useRef(onLocationChange)
  useLayoutEffect(() => {
    listener.current = onLocationChange
  }, [onLocationChange])
  const turnPrivate = (shown: string) => {
    const at = shown || address.current
    onPrivate(privateTab ? "" : (forwards.current?.cloudAddress(at) ?? at))
  }
  const [parked, setParked] = useState(!active)
  const shown = useRef(active)
  const tell = useCallback((location: BrowserLocation) => {
    const cloud = forwards.current?.cloudAddress(location.url) ?? null
    listener.current?.(cloud === null ? location : { ...location, cloud })
  }, [])
  const park = useCallback(() => {
    setParked(true)
    if (address.current)
      tell({
        url: address.current,
        favicon: null,
        audible: false,
        parked: true,
      })
  }, [tell])
  const { leftPages } = useBrowserRuntime()
  const leave = useRef<(() => Promise<LeftPage | null>) | null>(null)
  const farewell = useCallback(async () => {
    const page = (await leave.current?.()) ?? null
    return () => leftPages.keep(tell, page)
  }, [leftPages, tell])
  const attach = useCallback(
    (visible: boolean) => {
      leftPages.forget(tell)
      residency.attach(park, visible, farewell)
    },
    [farewell, leftPages, park, tell],
  )
  const left = useCallback(() => leftPages.of(tell, address.current), [leftPages, tell])
  useEffect(() => () => leftPages.forget(tell), [leftPages, tell])
  const weigh = useCallback((use: PageUse) => residency.weigh(park, use), [park])
  const remember = useCallback(
    (location: BrowserLocation) => {
      if (disconnect !== generation.current) return
      address.current = location.url
      tell(location)
    },
    [disconnect, tell],
  )
  const detach = useCallback(() => residency.release(park), [park])
  useLayoutEffect(() => {
    shown.current = active
  }, [active])
  const failing = useRef<(cause: unknown) => void>(() => undefined)
  const [reopened, setReopened] = useState(0)
  const failed = useCallback(
    (cause: unknown, unseen: boolean) => {
      if (!unseen) failing.current(cause)
      else if (shown.current) setReopened((times) => times + 1)
      else park()
    },
    [park],
  )
  useLayoutEffect(() => {
    residency.visibility(park, active)
    if (active) setParked(false)
  }, [active, park])
  if (parked) return null
  return (
    <BrowserBoundary
      {...region}
      hidden={!active}
      key={`${disconnect}:${reopened}`}
      bar={bar}
      trailing={trailing}
    >
      {(fail) => {
        failing.current = fail
        return (
          <BrowserSurface
            {...region}
            cloud={!!forwardSource}
            initialError={
              disconnect && !address.current
                ? "Cloud connection closed. Enter the cloud localhost address to reconnect."
                : ""
            }
            active={active}
            initialUrl={address.current}
            onLocationChange={remember}
            onPicture={onPicture}
            onPageGone={onPageGone}
            controlRef={controlRef}
            tabId={tabId}
            takes={takes}
            peek={peek}
            trailing={trailing}
            bar={bar}
            privateTab={privateTab}
            onOpenTab={onOpenTab}
            onOpenPreview={onOpenPreview}
            onPagePress={onPagePress}
            onPageKey={onPageKey}
            onPrivate={turnPrivate}
            onOpenHistory={onOpenHistory}
            onOpenBookmarks={onOpenBookmarks}
            {...(onAsk ? { onAsk } : {})}
            pageAsk={pageAsk}
            elementTarget={elementTarget}
            resolveAddress={resolveAddress}
            onAttach={attach}
            onUse={weigh}
            onDetach={detach}
            left={left}
            leaveRef={leave}
            onFailure={failed}
          />
        )
      }}
    </BrowserBoundary>
  )
}
