import { useLayoutEffect } from "react"
import { useVisibilityPoll } from "../../../clock"
import { flat, sideOf } from "../model/fold"
import { degreesOf } from "../model/held"
import type { Phone } from "../model/phones"
import type { PictureSize } from "../application/ports"
import type { SimulatorsHere } from "./simulators-context"
import { useFold } from "./use-fold"
import { usePicture } from "./use-picture"
import { useRoll } from "./use-roll"
import { useSeenFold } from "./use-seen-fold"

const fadeLookMs = 200

export interface Pose {
  readonly degrees: number
  readonly roll: number
  readonly size?: PictureSize | undefined
}

export function useLivePhone({
  here,
  phone,
  onEnded,
  onFold,
  pose,
}: {
  here: SimulatorsHere
  phone: Phone
  onEnded: () => void
  onFold: (degrees: number) => void
  pose?: Pose
}) {
  const picture = usePicture({ here, phone, onEnded })
  const { held, size, screens } = picture
  const { model } = phone
  const lit = model?.folds && size ? sideOf(size, model) : undefined
  const usual = lit === undefined ? (pose?.degrees ?? 0) : lit === "inside" ? flat : 0
  const folding = useFold(held?.hinge, usual, onFold)
  const seen = useSeenFold(folding, lit)
  const { isAtRest } = seen
  useLayoutEffect(() => screens.rest(isAtRest), [isAtRest, screens])
  useVisibilityPoll({
    enabled: !isAtRest,
    intervalMs: fadeLookMs,
    refreshOnVisible: false,
    onPoll: screens.look,
  })
  const turned = held && (model?.folds ? degreesOf(held.orientation) : held.turn)
  const roll = useRoll(turned ?? pose?.roll ?? 0)
  return { picture, folding, seen, roll }
}
