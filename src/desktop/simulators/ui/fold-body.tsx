import {
  useEffect,
  useLayoutEffect,
  useRef,
  type CSSProperties,
  type ReactNode,
} from "react"
import type { FoldScreens } from "../adapters/browser/fold-screens"
import { openPhoneScene, type PhoneScene } from "../adapters/browser/phone-scene"
import { isShut, type Side } from "../model/fold"
import {
  faceBox,
  innerRound,
  isPartSeen,
  partIsOf,
  parts,
  round,
} from "../model/fold-space"
import { dims } from "../model/glide"
import { isLying } from "../model/held"
import type { FoldPlace } from "./use-fold-space"
import { useGlide } from "./use-glide"

const aroundPhone = 72

type Style = CSSProperties & Record<`--${string}`, string | number>

export function FoldBody({
  place: { ref, box, leaf, space },
  degrees,
  side,
  isAtRest = false,
  screens,
  children,
}: {
  place: FoldPlace
  degrees: number
  side: Side
  isAtRest?: boolean
  screens?: FoldScreens
  children?: ReactNode
}) {
  const isBentShut = isShut(degrees)
  const lit = isAtRest && isBentShut === (side === "outside") ? side : undefined
  const outside = useGlide(lit === "inside" ? 0 : 1, dims)
  const inside = useGlide(lit === "outside" ? 0 : 1, dims)
  const host = useRef<HTMLDivElement>(null)
  const scene = useRef<PhoneScene>(undefined)
  useLayoutEffect(() => {
    if (!host.current) return
    const opened = openPhoneScene(host.current)
    scene.current = opened
    const show = (each: Side) => {
      const picture = screens?.of(each)
      if (picture) opened?.picture(each, picture)
    }
    show("outside")
    show("inside")
    const ends = screens?.onShown(show)
    return () => {
      ends?.()
      opened?.close()
      scene.current = undefined
    }
  }, [screens])
  useLayoutEffect(() => {
    if (box.width === 0) return
    scene.current?.pose({
      space,
      leaf,
      degrees,
      width: box.width + aroundPhone * 2,
      height: box.height + aroundPhone * 2,
      glow: { outside, inside },
    })
  }, [screens, space, leaf, degrees, box, outside, inside])
  useEffect(
    () => screens?.seenAs(space.dots * (leaf.high - leaf.rim * 2) * devicePixelRatio),
    [screens, space.dots, leaf],
  )
  const style: Style = {
    "--fold-leaf": `${space.dots}px`,
    "--fold-high": `${space.dots * leaf.high}px`,
    "--fold-rim": `${space.dots * leaf.rim}px`,
    "--fold-round": `${space.dots * round}px`,
    "--fold-inner-round": `${space.dots * innerRound}px`,
  }
  return (
    <div
      ref={ref}
      className="phone-fold"
      data-bent={isBentShut ? "shut" : "spread"}
      data-lit={lit}
      style={style}
    >
      <div
        ref={host}
        className="fold-scene"
        aria-hidden="true"
        style={{ inset: -aroundPhone }}
      />
      {parts.map((part) => (
        <div
          key={part}
          className="fold-face"
          data-part={part}
          hidden={!isPartSeen(degrees, part)}
          style={{ transform: `matrix3d(${faceBox(space, leaf, part).join()})` }}
        >
          <div className="fold-screen">
            <div className="fold-over">{partIsOf(part) === side ? children : null}</div>
          </div>
        </div>
      ))}
    </div>
  )
}

export function UponFold({
  place: { space, leaf },
  children,
}: {
  place: FoldPlace
  children: ReactNode
}) {
  const [wide, high] = [space.dots, space.dots * leaf.high]
  const isOnSide = isLying(Math.round(space.roll / 90) * 90)
  const style: Style = {
    "--upon-wide": `${isOnSide ? high : wide}px`,
    "--upon-high": `${isOnSide ? wide : high}px`,
  }
  return (
    <div className="phone-upon" style={style}>
      {children}
    </div>
  )
}
