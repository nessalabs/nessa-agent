import {
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
} from "react"
import { BrowserResidency } from "./browser-residency"
import { BrowserSurface } from "./browser-surface"

const residency = new BrowserResidency()
export type BrowserLocation = { url: string; favicon: string | null; parked?: boolean }

/** Mount in a sized flex container. Set active to false when the host is
 * covered or hidden. Unmounting releases the view immediately. A parked view
 * reloads its last address when revealed, starting a fresh browsing session. */
export function BrowserView({
  active = true,
  initialUrl = "",
  onLocationChange,
  ...region
}: HTMLAttributes<HTMLElement> & {
  active?: boolean
  initialUrl?: string
  onLocationChange?: (location: BrowserLocation) => void
}) {
  const address = useRef(initialUrl)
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
      active={active}
      initialUrl={address.current}
      onLocationChange={remember}
      onAttach={attach}
    />
  )
}
