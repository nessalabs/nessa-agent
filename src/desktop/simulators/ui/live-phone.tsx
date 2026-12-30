import {
  useEffect,
  useRef,
  useState,
  type ClipboardEvent,
  type KeyboardEvent,
  type PointerEvent,
} from "react"
import { useVisibilityPoll } from "../../../clock"
import { inputOfKey, type PhoneInput } from "../model/phone-inputs"
import type { Phone } from "../model/phones"
import { spotIn, stillTellMs, touchAfter, touchDown, type Touch } from "../model/touch"
import type { AgentUse } from "../model/agent-touch"
import { AgentArrow } from "./agent-arrow"
import { PhoneBody } from "./phone-body"
import type { PictureState } from "../model/picture-retry"
import type { SimulatorsHere } from "./simulators-context"
import { usePicture } from "./use-picture"

export interface ShownPicture {
  readonly state: PictureState
  readonly again: () => void
}

export function LivePhone({
  here,
  phone,
  agentUse,
  onInput,
  onPasted,
  onEnded,
  onPicture,
}: {
  here: SimulatorsHere
  phone: Phone
  agentUse: AgentUse | undefined
  onInput: (input: PhoneInput, isRepeat?: boolean) => void
  onPasted: (text: string) => void
  onEnded: () => void
  onPicture: (picture: ShownPicture | undefined) => void
}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const down = useRef<Touch | undefined>(undefined)
  const [mark, setMark] = useState<{
    at: Touch["at"]
    number: number
    isDown: boolean
  }>()
  const { state, size, again } = usePicture({
    here,
    phoneId: phone.phoneId,
    canvas,
    onEnded,
  })
  useEffect(() => onPicture({ state, again }), [state, again, onPicture])
  useEffect(() => () => onPicture(undefined), [onPicture])
  const spotOf = (event: PointerEvent<HTMLDivElement>) =>
    spotIn(event.currentTarget.getBoundingClientRect(), {
      x: event.clientX,
      y: event.clientY,
    })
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
    event.currentTarget.setPointerCapture?.(event.pointerId)
    tell(touchDown(here.source.newTouchId(), spotOf(event)))
  }
  const follow = (event: PointerEvent<HTMLDivElement>, isLifted: boolean) => {
    if (down.current && event.isPrimary)
      tell(touchAfter(down.current, spotOf(event), isLifted))
  }
  useVisibilityPoll({
    enabled: mark?.isDown === true,
    intervalMs: stillTellMs,
    refreshOnVisible: false,
    onPoll: () => {
      if (down.current) tell(touchAfter(down.current, down.current.at))
    },
  })
  const onKeyDown = (event: KeyboardEvent) => {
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
    const text = event.clipboardData.getData("text/plain")
    if (!text) return
    event.preventDefault()
    onPasted(text)
  }
  return (
    <PhoneBody phone={phone} size={size}>
      <div
        className="phone-touch"
        role="application"
        tabIndex={0}
        aria-label={`Screen of ${phone.name}`}
        data-picture={state.is}
        data-phone-focus=""
        onPointerDown={onPointerDown}
        onPointerMove={(event) => follow(event, false)}
        onPointerUp={(event) => follow(event, true)}
        onPointerCancel={(event) => follow(event, true)}
        onKeyDown={onKeyDown}
        onPaste={onPaste}
      >
        <canvas ref={canvas} className="phone-picture" aria-hidden="true" />
        {mark ? (
          <span
            key={mark.number}
            className="phone-finger"
            data-down={mark.isDown || undefined}
            style={{ left: `${mark.at.x / 100}%`, top: `${mark.at.y / 100}%` }}
          />
        ) : null}
        <AgentArrow use={agentUse} limits={here.source.limits} />
      </div>
      {state.is === "opening" && state.failures === 0 ? (
        <p className="phone-picture-first" role="status">
          Getting the picture
        </p>
      ) : null}
    </PhoneBody>
  )
}
