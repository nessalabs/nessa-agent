import {
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
} from "react"
import { BrowserForwards, type BrowserForwardSource } from "./browser-forwards"
import { BrowserResidency } from "./browser-residency"
import { BrowserSurface } from "./browser-surface"

const residency = new BrowserResidency()
export type BrowserLocation = { url: string; favicon: string | null; parked?: boolean }

/** Mount in a sized flex container. Set active to false when the host is
 * covered or hidden. Unmounting releases the view immediately. A parked view
 * reloads its last address when revealed, starting a fresh browsing session. */
type BrowserProps = HTMLAttributes<HTMLElement> & {
  active?: boolean
  forwardSource?: BrowserForwardSource
  initialUrl?: string
  onLocationChange?: (location: BrowserLocation) => void
}

export function BrowserView(props: BrowserProps) {
  const [owner, setOwner] = useState({ source: props.forwardSource, generation: 0 })
  if (owner.source !== props.forwardSource) {
    setOwner({ source: props.forwardSource, generation: owner.generation + 1 })
  }
  return <OwnedBrowser key={owner.generation} {...props} />
}

function OwnedBrowser({
  active = true,
  initialUrl = "",
  onLocationChange,
  forwardSource,
  ...region
}: BrowserProps) {
  const [disconnect, setDisconnect] = useState(0)
  const address = useRef(initialUrl)
  const forwards = useRef<BrowserForwards | null>(null)
  useLayoutEffect(() => {
    const owner = forwardSource
      ? new BrowserForwards(forwardSource, (port) => {
          if (!address.current) return
          const location = new URL(address.current)
          if (location.hostname !== "127.0.0.1" || Number(location.port || 80) !== port)
            return
          address.current = ""
          listener.current?.({ url: "", favicon: null })
          setDisconnect((n) => n + 1)
        })
      : null
    forwards.current = owner
    return () => {
      owner?.close()
      forwards.current = null
    }
  }, [forwardSource])
  const resolveAddress = useCallback(
    async (url: string) => (forwards.current ? forwards.current.resolve(url) : url),
    [],
  )
  const listener = useRef(onLocationChange)
  useLayoutEffect(() => {
    listener.current = onLocationChange
  }, [onLocationChange])
  const [parked, setParked] = useState(!active)
  const park = useCallback(() => {
    setParked(true)
    if (address.current)
      listener.current?.({ url: address.current, favicon: null, parked: true })
  }, [])
  const attach = useCallback(
    (visible: boolean) => residency.attach(park, visible),
    [park],
  )
  const remember = useCallback((location: BrowserLocation) => {
    address.current = location.url
    listener.current?.(location)
  }, [])
  useLayoutEffect(() => () => residency.release(park), [park])
  useLayoutEffect(() => {
    residency.visibility(park, active)
    if (active) setParked(false)
  }, [active, park])
  if (parked) return null
  return (
    <BrowserSurface
      {...region}
      key={disconnect}
      cloud={!!forwardSource}
      initialError={
        disconnect && !address.current
          ? "Cloud connection closed. Enter the cloud localhost address to reconnect."
          : ""
      }
      active={active}
      initialUrl={address.current}
      onLocationChange={remember}
      resolveAddress={resolveAddress}
      onAttach={attach}
    />
  )
}
