import { browserFavicons } from "../../browser/favicon-cache"
import type { SiteIcon } from "../ui/transcript/site-icon"

export const faviconSiteIcon: SiteIcon = ({ href, fallback }) => {
  const icon = URL.canParse(href) ? browserFavicons.peek(href) : null
  return icon ? <img className="workspace-step-favicon" src={icon} alt="" /> : fallback
}
