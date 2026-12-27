import {
  useRef,
  useState,
  type ClipboardEvent,
  type KeyboardEvent,
  type PointerEvent,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { useElapsed } from "../../../clock"
import { inputOfKey, type PhoneInput } from "../model/phone-inputs"
import type { Phone } from "../model/phones"
import { inputOfTouch, type Finger } from "../model/touch"
import { PhoneBody } from "./phone-body"
import type { PictureState } from "../model/picture-retry"
import type { SimulatorsHere } from "./simulators-context"
import { usePicture } from "./use-picture"

function PictureNote({ state, onAgain }: { state: PictureState; onAgain: () => void }) {
  if (state.is === "shown") return null
  if (state.is === "opening" && state.failures === 0)
    return (
      <p className="phone-picture-first" role="status">
        Getting the picture
      </p>
    )
  if (state.is === "opening" || state.is === "waiting")
    return (
      <p className="phone-picture-note" role="status">
        The picture stopped. Reconnecting
      </p>
    )
  if (state.is === "denied")
    return (
      <p className="phone-picture-note" role="status">
        You can’t see this phone
      </p>
    )
  return (
    <p className="phone-picture-note" role="status">
      Couldn’t reconnect. The phone is still on
      <Button type="button" size="sm" className="phone-text-button" onClick={onAgain}>
        Try again
      </Button>
    </p>
  )
}

export function LivePhone({
  here,
  phone,
  onInput,
  onPasted,
  onEnded,
}: {
  here: SimulatorsHere
  phone: Phone
  onInput: (input: PhoneInput, isRepeat?: boolean) => void
  onPasted: (text: string) => void
  onEnded: () => void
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
    onInput(inputOfTouch(box, began, finger(event)))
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
      </div>
      <PictureNote state={state} onAgain={again} />
    </PhoneBody>
  )
}
