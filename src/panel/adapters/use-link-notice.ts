import * as React from "react"

import { onLinkNotOpened, type LinkNotOpened } from "../../host"
import { linkNotice, type LinkNotice } from "../application/link-notice"

export interface PanelLinkNotice {
  notice: LinkNotice | null
  dismiss: () => void
}

export function usePanelLinkNotice(): PanelLinkNotice {
  const [link, setLink] = React.useState<LinkNotOpened | null>(null)

  React.useEffect(() => {
    let stale = false
    const subscription = onLinkNotOpened((notOpened) => {
      if (stale) return
      if (notOpened.detail)
        console.warn("[nessa] a link was not opened", notOpened.url, notOpened.detail)
      setLink(notOpened)
    })
    return () => {
      stale = true
      void subscription.then((unlisten) => unlisten())
    }
  }, [])

  const dismiss = React.useCallback(() => setLink(null), [])
  return { notice: link ? linkNotice(link) : null, dismiss }
}
