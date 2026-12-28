import { useLayoutEffect, useRef, useState } from "react"
import { useStore } from "react-redux"
import type { DesktopState, DesktopStore } from "../../../store"
import { selectColumnCount, selectPaneShape } from "./selectors"

export const spareFoldFrame = 2

export const paneBoxFrame = 3

export const listPaintFrame = 5

interface Listener {
  frames: number
  notify: () => void
}

interface Arrangement {
  columns: number
  shape: string
}

interface Gate {
  painted: number
  shape: string
  waiting: number | null
  waitingShape: string | null
  at: number
  settled: number
  epoch: number
  frames: number[]
  listeners: Set<Listener>
  unsubscribe: () => void
}

const gates = new WeakMap<DesktopStore, Gate>()

function arrangement(store: DesktopStore): Arrangement {
  const state = store.getState()
  return { columns: selectColumnCount(state), shape: selectPaneShape(state) }
}

function sameArrangement(
  columns: number,
  shape: string,
  otherColumns: number,
  otherShape: string,
) {
  return columns === otherColumns && shape === otherShape
}

function cancel(gate: Gate) {
  for (const id of gate.frames) cancelAnimationFrame(id)
  gate.frames = []
  gate.waiting = null
  gate.waitingShape = null
  gate.at = 0
}

function recordPainted(gate: Gate, now: Arrangement) {
  gate.painted = now.columns
  gate.shape = now.shape
}

function arm(gate: Gate, store: DesktopStore) {
  const now = arrangement(store)
  if (gate.waiting === now.columns && gate.waitingShape === now.shape) return
  cancel(gate)
  const paint = now
  gate.waiting = paint.columns
  gate.waitingShape = paint.shape
  let span = paneBoxFrame
  for (const listener of gate.listeners) span = Math.max(span, listener.frames)
  const queue = (left: number) => {
    const id = requestAnimationFrame(() => {
      if (gate.waiting !== paint.columns || gate.waitingShape !== paint.shape) return
      const at = span - left + 1
      gate.at = at
      if (left > 1) queue(left - 1)
      if (at === paneBoxFrame) recordPainted(gate, paint)
      if (left === 1) {
        gate.frames = []
        gate.waiting = null
        gate.waitingShape = null
        gate.settled = paint.columns
        gate.epoch += 1
        recordPainted(gate, paint)
      }
      for (const listener of gate.listeners) {
        if (listener.frames === at) listener.notify()
      }
    })
    gate.frames.push(id)
  }
  queue(span)
}

function gateFor(store: DesktopStore): Gate {
  const existing = gates.get(store)
  if (existing) return existing
  const now = arrangement(store)
  const gate: Gate = {
    painted: now.columns,
    shape: now.shape,
    waiting: null,
    waitingShape: null,
    at: 0,
    settled: now.columns,
    epoch: 0,
    frames: [],
    listeners: new Set<Listener>(),
    unsubscribe: () => {},
  }
  gate.unsubscribe = store.subscribe(() => {
    const next = arrangement(store)
    if (gate.waiting === next.columns && gate.waitingShape === next.shape) {
      for (const listener of gate.listeners) {
        if (listener.frames <= gate.at) listener.notify()
      }
      return
    }
    if (sameArrangement(next.columns, next.shape, gate.painted, gate.shape)) {
      cancel(gate)
      for (const listener of gate.listeners) listener.notify()
      return
    }
    arm(gate, store)
  })
  gates.set(store, gate)
  return gate
}

export function listMeasureHeld(store: DesktopStore): boolean {
  const gate = gates.get(store)
  if (!gate) return false
  if (gate.waiting !== null) return true
  return selectColumnCount(store.getState()) !== gate.settled
}

export function listMeasureEpoch(store: DesktopStore): number {
  return gates.get(store)?.epoch ?? 0
}

function release(store: DesktopStore, gate: Gate) {
  if (gate.listeners.size > 0) return
  cancel(gate)
  gate.unsubscribe()
  gates.delete(store)
}

export function usePaintedWithPanes<T>(
  select: (state: DesktopState) => T,
  frames = paneBoxFrame,
): T {
  const store = useStore() as DesktopStore
  const [value, setValue] = useState(() => select(store.getState()))
  const shown = useRef(value)
  const selectRef = useRef(select)
  selectRef.current = select
  useLayoutEffect(() => {
    const gate = gateFor(store)
    const listener: Listener = {
      frames,
      notify: () => {
        const next = selectRef.current(store.getState())
        if (Object.is(shown.current, next)) return
        shown.current = next
        setValue(next)
      },
    }
    gate.listeners.add(listener)
    const live = selectRef.current(store.getState())
    const mounted = arrangement(store)
    if (
      gate.waiting === null &&
      sameArrangement(mounted.columns, mounted.shape, gate.painted, gate.shape) &&
      !Object.is(shown.current, live)
    ) {
      shown.current = live
      setValue(live)
    }
    return () => {
      gate.listeners.delete(listener)
      release(store, gate)
    }
  }, [store, frames])
  return value
}
