import {
  useEffect,
  useRef,
  useState,
  type ClipboardEvent,
  type KeyboardEvent,
  type PointerEvent,
} from "react"
import { useElapsed } from "../../../clock"
import { inputOfKey, type PhoneInput } from "../model/phone-inputs"
import type { Phone } from "../model/phones"
import { inputOfTouch, type Finger } from "../model/touch"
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
  const elapsed = useElapsed()
  const down = useRef<Finger | undefined>(undefined)
  const [touch, setTouch] = useState<{ x: number; y: number; number: number }>()
  const { state, size, again } = usePicture({
    here,
    phoneId: phone.phoneId,
    canvas,
    onEnded,
  })
  useEffect(() => onPicture({ state, again }), [state, again, onPicture])
  useEffect(() => () => onPicture(undefined), [onPicture])
  const finger = ({ clientX, clientY }: PointerEvent): Finger => ({
    x: clientX,
    y: clientY,
    at: elapsed(),
  })
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !event.isPrimary) return
    event.currentTarget.setPointerCapture?.(event.pointerId)
    down.current = finger(event)
    const box = event.currentTarget.getBoundingClientRect()
    setTouch((last) => ({
      x: event.clientX - box.left,
      y: event.clientY - box.top,
      number: (last?.number ?? 0) + 1,
    }))
  }
  const onPointerUp = (event: PointerEvent<HTMLDivElement>) => {
    const began = down.current
    down.current = undefined
    if (!began || state.is !== "shown") return
    const box = event.currentTarget.getBoundingClientRect()
    onInput(inputOfTouch(box, began, finger(event), here.source.limits))
  }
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
        onPointerUp={onPointerUp}
        onPointerCancel={() => {
          down.current = undefined
        }}
        onKeyDown={onKeyDown}
        onPaste={onPaste}
      >
        <canvas ref={canvas} className="phone-picture" aria-hidden="true" />
        {touch ? (
          <span
            key={touch.number}
            className="phone-touched"
            style={{ left: touch.x, top: touch.y }}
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
