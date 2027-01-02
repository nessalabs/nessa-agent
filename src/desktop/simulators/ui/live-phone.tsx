import {
  useEffect,
  useRef,
  useState,
  type ClipboardEvent,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from "react"
import { useVisibilityPoll } from "../../../clock"
import { inputOfKey, type PhoneInput } from "../model/phone-inputs"
import type { Phone } from "../model/phones"
import type { PictureSize } from "../application/ports"
import { isOn, sideOf, uprightPart } from "../model/fold"
import { placeOnFold } from "../model/fold-space"
import {
  spotAt,
  spotIn,
  stillTellMs,
  touchAfter,
  touchDown,
  whole,
  type Finger,
  type Touch,
} from "../model/touch"
import type { Thing } from "../model/things"
import type { AgentUse } from "../model/agent-touch"
import { AgentArrow } from "./agent-arrow"
import { PhoneBody, Upright } from "./phone-body"
import { FoldBody, UponFold } from "./fold-body"
import { PhoneStarting, slowWords } from "./waiting-phone"
import type { SimulatorsHere } from "./simulators-context"
import { useFoldSpace } from "./use-fold-space"
import { useIsSlow } from "./use-is-slow"
import type { Pointing } from "./use-pointing"
import type { SeenFold } from "./use-seen-fold"
import type { LivePicture } from "./use-picture"

const pointKeys: Readonly<Partial<Record<string, (pointing: Pointing) => void>>> = {
  ArrowDown: ({ step }) => step(1),
  ArrowRight: ({ step }) => step(1),
  ArrowUp: ({ step }) => step(-1),
  ArrowLeft: ({ step }) => step(-1),
  Enter: ({ pick }) => pick(),
}

const within = (part: number) => `max(4px, ${part / 100}%)`
const placeOf = ({ x, y, width, height }: Thing) => ({
  left: within(x),
  top: within(y),
  right: within(whole - x - width),
  bottom: within(whole - y - height),
})

export function LivePhone({
  here,
  phone,
  agentUse,
  onInput,
  onPasted,
  picture,
  lastSize,
  pointing,
  roll,
  fold: { degrees, isAtRest },
  leafDots,
}: {
  here: SimulatorsHere
  phone: Phone
  agentUse: AgentUse | undefined
  onInput: (input: PhoneInput, isRepeat?: boolean) => void
  onPasted: (text: string) => void
  picture: LivePicture
  lastSize?: PictureSize | undefined
  pointing?: Pointing
  roll: number
  fold: SeenFold
  leafDots?: number
}) {
  const { canvas, screens, state, size } = picture
  const screen = useRef<HTMLDivElement>(null)
  const isPointing = pointing?.isOn === true
  useEffect(() => {
    if (isPointing) screen.current?.focus()
  }, [isPointing])
  const down = useRef<Touch | undefined>(undefined)
  const [mark, setMark] = useState<{
    at: Touch["at"]
    number: number
    isDown: boolean
  }>()
  const folding = phone.model?.folds ? phone.model : undefined
  const side = folding && size ? sideOf(size, folding) : "outside"
  const place = useFoldSpace({ model: folding, degrees, roll, dots: leafDots })
  const spotOf = (event: PointerEvent<HTMLDivElement>): Finger | undefined => {
    const box = event.currentTarget.getBoundingClientRect()
    const at = { x: event.clientX, y: event.clientY }
    if (!folding) return spotIn(box, at)
    const { space, leaf } = place
    if (space.dots === 0) return undefined
    const from = {
      x: at.x - box.left - box.width / 2,
      y: at.y - box.top - box.height / 2,
    }
    const found = placeOnFold(from, space, degrees, leaf, side)
    if (!found || (!down.current && !isOn(found))) return undefined
    return spotAt(uprightPart(found, roll))
  }
  const tell = (touch: Touch) => {
    down.current = touch.isLifted ? undefined : touch
    onInput(touch)
    setMark((last) => ({
      at: touch.at,
      number: (last?.number ?? 0) + (touch.step === 0 ? 1 : 0),
      isDown: !touch.isLifted,
    }))
  }
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !event.isPrimary || state.is !== "shown") return
    const at = spotOf(event)
    if (!at) return
    if (pointing?.isOn) return pointing.pick(at)
    event.currentTarget.setPointerCapture?.(event.pointerId)
    tell(touchDown(here.source.newTouchId(), at))
  }
  const follow = (event: PointerEvent<HTMLDivElement>, isLifted: boolean) => {
    if (down.current && event.isPrimary)
      tell(touchAfter(down.current, spotOf(event) ?? down.current.at, isLifted))
  }
  useVisibilityPoll({
    enabled: mark?.isDown === true,
    intervalMs: stillTellMs,
    refreshOnVisible: false,
    onPoll: () => {
      if (down.current) tell(touchAfter(down.current, down.current.at))
    },
  })
  const pointByKey = (event: KeyboardEvent) => {
    const does = pointKeys[event.key]
    if (!pointing || !does || event.metaKey || event.ctrlKey || event.altKey) return
    event.preventDefault()
    event.stopPropagation()
    does(pointing)
  }
  const onKeyDown = (event: KeyboardEvent) => {
    if (pointing?.isOn) return pointByKey(event)
    const input = inputOfKey({
      key: event.key,
      altKey: event.altKey,
      ctrlKey: event.ctrlKey,
      metaKey: event.metaKey,
      isComposing: event.nativeEvent.isComposing,
    })
    if (!input) return
    event.preventDefault()
    event.stopPropagation()
    onInput(input, event.repeat)
  }
  const onPaste = (event: ClipboardEvent) => {
    if (pointing?.isOn) return
    const text = event.clipboardData.getData("text/plain")
    if (!text) return
    event.preventDefault()
    onPasted(text)
  }
  const marks = (
    <Upright roll={roll}>
      {mark ? (
        <span
          key={mark.number}
          className="phone-finger"
          data-down={mark.isDown || undefined}
          style={{ left: `${mark.at.x / 100}%`, top: `${mark.at.y / 100}%` }}
        />
      ) : null}
      {pointing?.pointed?.thing ? (
        <span className="phone-pointed" style={placeOf(pointing.pointed.thing)} />
      ) : null}
      <AgentArrow use={agentUse} limits={here.source.limits} />
    </Upright>
  )
  const isFirst = state.is === "opening" && state.failures === 0
  const isSlow = useIsSlow(isFirst)
  const first = isFirst ? (
    <PhoneStarting words="Getting the picture" slow={isSlow ? slowWords : undefined} />
  ) : null
  const touch = (children: ReactNode) => (
    <div
      ref={screen}
      className="phone-touch"
      role="application"
      tabIndex={0}
      aria-label={`Screen of ${phone.name}`}
      data-picture={state.is}
      data-phone-focus=""
      data-pointing={isPointing || undefined}
      onPointerDown={onPointerDown}
      onPointerMove={(event) =>
        pointing?.isOn ? pointing.over(spotOf(event)) : follow(event, false)
      }
      onPointerLeave={() => {
        if (pointing?.isOn) pointing.over(undefined)
      }}
      onPointerUp={(event) => follow(event, true)}
      onPointerCancel={(event) => follow(event, true)}
      onKeyDown={onKeyDown}
      onPaste={onPaste}
    >
      {children}
    </div>
  )
  if (folding)
    return (
      <div className="phone-stage">
        {touch(
          <>
            <canvas ref={canvas} hidden />
            <FoldBody
              place={place}
              degrees={degrees}
              side={side}
              isAtRest={isAtRest}
              screens={screens}
            >
              {marks}
            </FoldBody>
          </>,
        )}
        {first && <UponFold place={place}>{first}</UponFold>}
      </div>
    )
  return (
    <PhoneBody phone={phone} size={size ?? lastSize} roll={roll}>
      {touch(
        <>
          <canvas ref={canvas} className="phone-picture" aria-hidden="true" />
          {marks}
        </>,
      )}
      {first ? <Upright roll={roll}>{first}</Upright> : null}
    </PhoneBody>
  )
}
