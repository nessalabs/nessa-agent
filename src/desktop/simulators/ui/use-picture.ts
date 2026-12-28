import {
  useCallback,
  useEffect,
  useReducer,
  useRef,
  useState,
  type RefObject,
} from "react"
import { useElapsed, useVisibilityPoll } from "../../../clock"
import type { PictureSize } from "../application/ports"
import { newPicture, pictureState, waitOf } from "../model/picture-retry"
import type { SimulatorsHere } from "./simulators-context"

export function usePicture({
  here: { source, draw },
  phoneId,
  canvas,
  onEnded,
}: {
  here: SimulatorsHere
  phoneId: string
  canvas: RefObject<HTMLCanvasElement | null>
  onEnded: () => void
}) {
  const [state, tell] = useReducer(pictureState, newPicture)
  const [size, setSize] = useState<PictureSize>()
  const ended = useRef(onEnded)
  ended.current = onEnded
  const elapsed = useElapsed()
  useEffect(() => {
    if (!canvas.current) return
    let isOver = false
    let shownAt: number | undefined
    const picture = draw(canvas.current, setSize)
    const open = source.watch(phoneId, {
      draw: async (packet) => {
        await picture.draw(packet)
        if (isOver || packet.kind === "how") return
        shownAt ??= elapsed()
        tell({ type: "drawn" })
      },
      ended: (why) => {
        if (isOver) return
        const shownMs = shownAt === undefined ? 0 : elapsed() - shownAt
        tell({ type: "ended", why, shownMs })
        ended.current()
      },
    })
    return () => {
      isOver = true
      open.close()
      picture.close()
    }
  }, [source, draw, phoneId, canvas, state.round, elapsed])
  useVisibilityPoll({
    enabled: state.is === "waiting",
    intervalMs: waitOf(state),
    onPoll: () => tell({ type: "open" }),
  })
  const again = useCallback(() => tell({ type: "again" }), [])
  return { state, size, again }
}
