import { useMemo, useRef, type RefObject } from "react"
import {
  foldSpace,
  leafOf,
  type Box,
  type FoldSpace,
  type Leaf,
} from "../model/fold-space"
import { turns } from "../model/glide"
import type { PhoneModel } from "../model/phones"
import { useBox } from "./use-box"
import { useGlide } from "./use-glide"

export interface FoldPlace {
  readonly ref: RefObject<HTMLDivElement | null>
  readonly box: Box
  readonly leaf: Leaf
  readonly space: FoldSpace
}

const noModel = { width: 1, height: 1 }

export function useFoldSpace({
  model,
  degrees,
  roll,
  dots,
}: {
  model: PhoneModel | undefined
  degrees: number
  roll: number
  dots?: number
}): FoldPlace {
  const ref = useRef<HTMLDivElement>(null)
  const box = useBox(ref)
  const seenRoll = useGlide(roll, turns)
  const leaf = useMemo(() => leafOf(model ?? noModel), [model])
  const space = useMemo(
    () => foldSpace({ box, leaf, degrees, roll: seenRoll, dots }),
    [box, leaf, degrees, seenRoll, dots],
  )
  return { ref, box, leaf, space }
}
