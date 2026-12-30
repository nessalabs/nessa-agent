import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react"
import { durationToken } from "../../../adapters/motion"
import { reducedMotion } from "../../../adapters/motion-preference"
import { useBrowserRuntime } from "../../../browser/browser-runtime"
import {
  firstFlight,
  stepFlight,
  type LinkFlight,
  type LinkFlightEvent,
} from "../../../browser/model/link-flight"
import { flyFromLink, flyToLink } from "../../adapters/dom/link-flight"
import { originBox, originOf } from "../../adapters/dom/link-origin"

export function useLinkFlight({
  id,
  panel,
  coverPage,
  close,
}: {
  id: string
  panel: HTMLElement | null
  coverPage: () => Promise<boolean>
  close: () => void
}): { readonly fromLink: boolean; readonly askClose: () => void } {
  const { overlays } = useBrowserRuntime()
  const [origin] = useState(() => originOf(id))
  const flies = useCallback(
    () => origin !== null && !reducedMotion() && originBox(origin) !== null,
    [origin],
  )
  const [fromLink] = useState(flies)
  const flight = useRef<LinkFlight>(firstFlight(fromLink))
  const held = useRef(false)
  const wait = useRef<ReturnType<typeof setTimeout>>(undefined)

  const send = useCallback(
    (event: LinkFlightEvent): LinkFlight => {
      const before = flight.current
      const next = stepFlight(before, event)
      flight.current = next
      if (next === before || next.kind !== "gone") return next
      clearTimeout(wait.current)
      if (next.flies && origin && panel) flyToLink(panel, origin, overlays.changed)
      close()
      return next
    },
    [close, origin, overlays, panel],
  )

  useLayoutEffect(() => {
    if (!panel || !origin || flight.current.kind !== "opening") return
    const whenFree = (overlay: HTMLElement, then: () => void) => {
      held.current = true
      overlays.changed()
      return overlays.whenFree(overlay, () => {
        held.current = false
        then()
      })
    }
    return flyFromLink(panel, origin, whenFree, () => send({ kind: "landed" }))
  }, [origin, overlays, panel, send])

  useEffect(() => () => clearTimeout(wait.current), [])

  const askClose = useCallback(() => {
    if (send({ kind: "closeAsked", flies: !held.current && flies() }).kind !== "leaving")
      return
    wait.current = setTimeout(
      () => send({ kind: "uncovered" }),
      (panel && durationToken(panel, "--link-flight-wait")) ?? 0,
    )
    void coverPage().then((covered) => {
      if (panel?.isConnected) send({ kind: covered ? "covered" : "uncovered" })
    })
  }, [coverPage, flies, panel, send])

  return { fromLink, askClose }
}
