import { useCallback, useEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import type { SimulatorsSource } from "../application/ports"
import type { Spot } from "../model/phone-inputs"
import {
  nothingThere,
  pointable,
  pointedAt,
  pointedNext,
  pointedStill,
  readAgainMs,
  type Pointed,
  type ThingsThere,
} from "../model/things"

export interface Pointing {
  readonly isOn: boolean
  readonly pointed: Pointed | undefined
  readonly toggle: () => void
  readonly over: (at: Spot | undefined) => void
  readonly step: (by: 1 | -1) => void
  readonly pick: (at?: Spot) => void
}

const isInMenu = (at: EventTarget | null) =>
  at instanceof Element && at.closest("[data-radix-popper-content-wrapper]") !== null

export function usePointing({
  source,
  phoneId,
  drawnAs,
  onPicked,
}: {
  source: SimulatorsSource
  phoneId: string
  drawnAs: string
  onPicked: (pointed: Pointed) => void
}): Pointing {
  const [isOn, setIsOn] = useState(false)
  const [things, setThings] = useState<ThingsThere>()
  const [round, setRound] = useState(0)
  const [readRound, setReadRound] = useState(-1)
  const [pointed, setPointed] = useState<Pointed>()
  const [wanted, setWanted] = useState<Pointed>()
  const told = useRef(onPicked)
  told.current = onPicked
  const leave = useCallback(() => {
    setIsOn(false)
    setPointed(undefined)
    setWanted(undefined)
  }, [])
  const finish = useCallback(
    (picked: Pointed) => {
      leave()
      told.current(picked)
    },
    [leave],
  )
  useEffect(() => {
    setThings(undefined)
    setPointed(undefined)
    setWanted(undefined)
  }, [isOn, drawnAs])
  useEffect(() => {
    if (!isOn) return
    let isOver = false
    void source.things(phoneId).then((read) => {
      if (isOver) return
      const now = read.ok ? pointable(read.value) : nothingThere
      if (wanted) return finish(pointedStill(now, wanted))
      setThings(now)
      setReadRound(round)
      setPointed((last) => last && pointedStill(now, last))
    })
    return () => {
      isOver = true
    }
  }, [isOn, drawnAs, source, phoneId, round, wanted, finish])
  useEffect(() => {
    if (!isOn) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || isInMenu(event.target)) return
      event.preventDefault()
      event.stopPropagation()
      leave()
    }
    window.addEventListener("keydown", onKeyDown, true)
    return () => window.removeEventListener("keydown", onKeyDown, true)
  }, [isOn, leave])
  useVisibilityPoll({
    enabled: isOn && !wanted && things !== undefined && readRound === round,
    intervalMs: readAgainMs,
    onPoll: () => setRound((last) => last + 1),
  })
  return {
    isOn,
    pointed,
    toggle: () => (isOn ? leave() : setIsOn(true)),
    over: (at) => {
      if (!wanted) setPointed(at && pointedAt(things ?? nothingThere, at))
    },
    step: (by) => {
      if (!wanted)
        setPointed((last) => pointedNext(things ?? nothingThere, last, by) ?? last)
    },
    pick: (at) => {
      const picked = at ? pointedAt(things ?? nothingThere, at) : pointed
      setPointed(picked)
      setWanted(picked)
    },
  }
}
