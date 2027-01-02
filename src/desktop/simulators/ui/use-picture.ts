import {
  useCallback,
  useEffect,
  useReducer,
  useRef,
  useState,
  type RefObject,
} from "react"
import { useElapsed, useVisibilityPoll } from "../../../clock"
import type { Film, PhonePicture, PictureSize } from "../application/ports"
import { frameTurn, sideOf } from "../model/fold"
import type { Held } from "../model/held"
import type { Phone } from "../model/phones"
import {
  newPicture,
  pictureState,
  waitOf,
  type PictureState,
} from "../model/picture-retry"
import { foldScreens, type FoldScreens } from "../adapters/browser/fold-screens"
import type { SimulatorsHere } from "./simulators-context"

export interface LivePicture {
  readonly canvas: RefObject<HTMLCanvasElement | null>
  readonly screens: FoldScreens
  readonly state: PictureState
  readonly size: PictureSize | undefined
  readonly held: Held | undefined
  readonly again: () => void
  readonly photo: (turn: number) => Promise<Blob | undefined>
  readonly film: (turn: number, onFull: () => void) => Film | undefined
}

export function usePicture({
  here: { source, draw },
  phone: { phoneId, model },
  onEnded,
}: {
  here: SimulatorsHere
  phone: Phone
  onEnded: () => void
}): LivePicture {
  const canvas = useRef<HTMLCanvasElement>(null)
  const drawn = useRef<PhonePicture>(undefined)
  const [state, tell] = useReducer(pictureState, newPicture)
  const [size, setSize] = useState<PictureSize>()
  const [held, setHeld] = useState<Held>()
  const latest = useRef({ onEnded, model })
  latest.current = { onEnded, model }
  const elapsed = useElapsed()
  const [screens] = useState(() => foldScreens(elapsed))
  useEffect(() => {
    const from = canvas.current
    if (!from) return
    let isOver = false
    let shownAt: number | undefined
    const picture = draw(from, {
      turnOf: (raw) => frameTurn(raw, latest.current.model),
      onSize: setSize,
      onPainted: (painted) => {
        const folding = latest.current.model
        if (folding?.folds) screens.paint(from, sideOf(painted, folding))
      },
    })
    drawn.current = picture
    const open = source.watch(phoneId, {
      draw: async (packet) => {
        if (packet.kind === "held") {
          if (!isOver) setHeld(packet.held)
          return
        }
        await picture.draw(packet)
        if (isOver || packet.kind === "how") return
        shownAt ??= elapsed()
        tell({ type: "drawn" })
      },
      ended: (why) => {
        if (isOver) return
        const shownMs = shownAt === undefined ? 0 : elapsed() - shownAt
        tell({ type: "ended", why, shownMs })
        latest.current.onEnded()
      },
    })
    return () => {
      isOver = true
      open.close()
      picture.close()
    }
  }, [source, draw, phoneId, state.round, elapsed, screens])
  useVisibilityPoll({
    enabled: state.is === "waiting",
    intervalMs: waitOf(state),
    onPoll: () => tell({ type: "open" }),
  })
  const again = useCallback(() => tell({ type: "again" }), [])
  const photo = useCallback(async (turn: number) => drawn.current?.photo(turn), [])
  const film = useCallback(
    (turn: number, onFull: () => void) =>
      drawn.current?.film(turn, latest.current.model?.folds === true, onFull),
    [],
  )
  return { canvas, screens, state, size, held, again, photo, film }
}
