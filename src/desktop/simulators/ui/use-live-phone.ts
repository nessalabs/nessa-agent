import { useLayoutEffect } from "react"
import { useVisibilityPoll } from "../../../clock"
import { flat, sideOf } from "../model/fold"
import { degreesOf } from "../model/held"
import type { Phone } from "../model/phones"
import type { SimulatorsHere } from "./simulators-context"
import { useFold } from "./use-fold"
import { usePicture } from "./use-picture"
import { useRoll } from "./use-roll"
import { useSeenFold } from "./use-seen-fold"

const fadeLookMs = 200

export function useLivePhone({
  here,
  phone,
  onEnded,
  onFold,
}: {
  here: SimulatorsHere
  phone: Phone
  onEnded: () => void
  onFold: (degrees: number) => void
}) {
  const picture = usePicture({ here, phone, onEnded })
  const { held, size, painter } = picture
  const { model } = phone
  const lit = model?.folds && size ? sideOf(size, model) : undefined
  const folding = useFold(held.hinge, lit === "inside" ? flat : 0, onFold)
  const seen = useSeenFold(folding, lit)
  const { isAtRest } = seen
  useLayoutEffect(() => painter.rest(isAtRest), [isAtRest, painter])
  useVisibilityPoll({
    enabled: !isAtRest,
    intervalMs: fadeLookMs,
    refreshOnVisible: false,
    onPoll: painter.look,
  })
  const roll = useRoll(model?.folds ? degreesOf(held.orientation) : held.turn)
  return { picture, folding, seen, roll }
}
