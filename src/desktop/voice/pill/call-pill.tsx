import { useRef, type PointerEvent as ReactPointerEvent } from "react"
import { DesktopIcon } from "../../ui/icons"
import type { CallPicture, CallPress } from "../model/call-pill"
import { pillWords } from "../model/call-pill-words"
import "./call-pill.css"

const DRAG_AFTER = 3

export function CallPill({
  picture,
  onPress,
  onDrag,
}: {
  picture: CallPicture
  onPress: (press: CallPress) => void
  onDrag: () => void
}) {
  const pressed = useRef<{ x: number; y: number } | null>(null)
  const paused = picture.phase === "paused"
  const dragged = useRef(false)
  const moved = (event: ReactPointerEvent) => {
    const from = pressed.current
    if (!from || dragged.current || (event.buttons & 1) === 0) return
    if (Math.hypot(event.clientX - from.x, event.clientY - from.y) < DRAG_AFTER) return
    dragged.current = true
    onDrag()
  }
  const released = () => {
    pressed.current = null
  }
  return (
    <div
      className="call-pill"
      role="group"
      aria-label="Voice call"
      data-phase={picture.phase}
      data-microphone={picture.microphoneOn ? "on" : "off"}
    >
      <button
        type="button"
        className="call-pill-name"
        aria-label={`${picture.title}, ${pillWords(picture)}. Open chat`}
        onPointerDown={(event) => {
          if (event.button !== 0) return
          pressed.current = { x: event.clientX, y: event.clientY }
          dragged.current = false
        }}
        onPointerMove={moved}
        onPointerLeave={moved}
        onPointerUp={released}
        onPointerCancel={released}
        onClick={() => {
          const wasDrag = dragged.current
          dragged.current = false
          pressed.current = null
          if (!wasDrag) onPress("open")
        }}
      >
        <span className="call-pill-light" aria-hidden="true" />
        <span className="call-pill-words">
          <span className="call-pill-title">{picture.title}</span>
          <span className="call-pill-state">{pillWords(picture)}</span>
        </span>
      </button>
      <button
        type="button"
        className="call-pill-switch"
        aria-label={picture.speakerOn ? "Mute voice" : "Unmute voice"}
        onClick={() => onPress(picture.speakerOn ? "speaker-off" : "speaker-on")}
      >
        <DesktopIcon name={picture.speakerOn ? "speaker" : "speakerOff"} />
      </button>
      <button
        type="button"
        className="call-pill-switch"
        aria-label={picture.microphoneOn ? "Mute microphone" : "Unmute microphone"}
        onClick={() => onPress(picture.microphoneOn ? "mute" : "unmute")}
      >
        <DesktopIcon name={picture.microphoneOn ? "microphone" : "microphoneOff"} />
      </button>
      <button
        type="button"
        className="call-pill-switch"
        data-call-pause={paused ? "resume" : "pause"}
        aria-label={paused ? "Resume call" : "Pause call"}
        onClick={() => onPress(paused ? "resume" : "pause")}
      >
        <DesktopIcon name={paused ? "resume" : "pause"} />
      </button>
      <button
        type="button"
        className="call-pill-end"
        aria-label="End call"
        onClick={() => onPress("end")}
      >
        <DesktopIcon name="endCall" />
      </button>
    </div>
  )
}
