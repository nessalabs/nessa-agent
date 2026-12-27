import { useCallback, useState } from "react"

export function useReturnFocus(openerLeaves: () => boolean = () => false) {
  const [opener] = useState(() =>
    document.activeElement instanceof HTMLElement ? document.activeElement : null,
  )
  return useCallback(
    (event: Event) => {
      if (opener && opener !== document.body && opener.isConnected && !openerLeaves())
        return
      event.preventDefault()
      document
        .querySelector<HTMLElement>('[data-pane-focused] [aria-label="Message"]')
        ?.focus()
    },
    [opener, openerLeaves],
  )
}
