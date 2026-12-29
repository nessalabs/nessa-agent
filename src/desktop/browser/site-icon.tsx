import { useSyncExternalStore } from "react"
import { DesktopIcon } from "../ui/icons/icon-provider"
import { browserFavicons } from "./favicon-cache"

export function SiteIcon({ url }: { url: string }) {
  const favicon = useSyncExternalStore(browserFavicons.subscribe, () =>
    browserFavicons.peek(url),
  )
  return favicon ? (
    <img className="browser-address-favicon" src={favicon} alt="" draggable={false} />
  ) : (
    <DesktopIcon name="site" size={14} />
  )
}
