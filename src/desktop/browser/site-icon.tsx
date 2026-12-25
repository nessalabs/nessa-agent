import { DesktopIcon } from "../ui/icons/icon-provider"
import { browserFavicons } from "./favicon-cache"

export function SiteIcon({ url }: { url: string }) {
  const favicon = browserFavicons.peek(url)
  return favicon ? (
    <img className="browser-address-favicon" src={favicon} alt="" />
  ) : (
    <DesktopIcon name="site" size={14} />
  )
}
