import { useEffect, useReducer, useRef, useState, type RefObject } from "react"
import { useVisibilityPoll } from "../../../clock"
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
  useEffect(() => {
    if (!canvas.current) return
    let isOver = false
    const picture = draw(canvas.current, (size) => {
      setSize(size)
      tell({ type: "drawn" })
    })
    const open = source.watch(phoneId, {
      draw: async (packet) => {
        await picture.draw(packet)
        if (!isOver && packet.kind !== "how") tell({ type: "drawn" })
      },
      ended: (why) => {
        if (isOver) return
        tell({ type: "ended", why })
        ended.current()
      },
    })
    return () => {
      isOver = true
      open.close()
      picture.close()
    }
  }, [source, draw, phoneId, canvas, state.round])
  useVisibilityPoll({
    enabled: state.is === "waiting",
    intervalMs: waitOf(state),
    onPoll: () => tell({ type: "open" }),
  })
  return { state, size, again: () => tell({ type: "again" }) }
}
