import * as React from "react"

import { onLiveResize, onWindowResize } from "../../host"

const REACH = 64
const CONTACT = 6
const MAX_STRENGTH = 0.55

type Edge = "left" | "right" | "top" | "bottom"

function nearestEdge(x: number, y: number, box: DOMRect): Edge {
  const px = Math.min(Math.max(x, 0), box.width)
  const py = Math.min(Math.max(y, 0), box.height)
  const nearest = Math.min(px, box.width - px, py, box.height - py)
  if (nearest === px) return "left"
  if (nearest === box.width - px) return "right"
  if (nearest === py) return "top"
  return "bottom"
}

function ontoEdge(edge: Edge, x: number, y: number, box: DOMRect) {
  const px = Math.min(Math.max(x, 0), box.width)
  const py = Math.min(Math.max(y, 0), box.height)
  switch (edge) {
    case "left":
      return { x: 0, y: py }
    case "right":
      return { x: box.width, y: py }
    case "top":
      return { x: px, y: 0 }
    case "bottom":
      return { x: px, y: box.height }
  }
}

export function useEdgeReveal() {
  const glowRef = React.useRef<HTMLDivElement>(null)
  const panelRef = React.useRef<HTMLDivElement>(null)
  const point = React.useRef({ x: 0, y: 0 })
  const frame = React.useRef(0)
  const resizing = React.useRef(false)
  const grabbed = React.useRef<Edge>("left")

  React.useEffect(() => () => cancelAnimationFrame(frame.current), [])

  const paint = React.useCallback(() => {
    frame.current = 0
    const glow = glowRef.current
    const node = panelRef.current
    if (!glow || !node) return

    const box = node.getBoundingClientRect()
    const at = { x: point.current.x - box.left, y: point.current.y - box.top }
    const centre = resizing.current ? ontoEdge(grabbed.current, at.x, at.y, box) : at

    glow.style.setProperty("--edge-x", `${centre.x}px`)
    glow.style.setProperty("--edge-y", `${centre.y}px`)

    if (resizing.current) {
      glow.style.opacity = String(MAX_STRENGTH)
      return
    }

    if (at.x < 0 || at.y < 0 || at.x > box.width || at.y > box.height) {
      glow.style.opacity = "0"
      return
    }

    const distance = Math.min(at.x, at.y, box.width - at.x, box.height - at.y)
    const near = Math.min(Math.max((REACH - distance) / (REACH - CONTACT), 0), 1)
    glow.style.opacity = String(near * near * MAX_STRENGTH)
  }, [])

  React.useEffect(() => {
    const repaint = () => {
      if (!frame.current) frame.current = requestAnimationFrame(paint)
    }
    const live = onLiveResize((active) => {
      if (active && !resizing.current) {
        const box = panelRef.current?.getBoundingClientRect()
        if (box) {
          grabbed.current = nearestEdge(
            point.current.x - box.left,
            point.current.y - box.top,
            box,
          )
        }
      }
      resizing.current = active
      repaint()
    })
    const sized = onWindowResize(repaint)
    return () => {
      void live.then((unlisten) => unlisten())
      void sized.then((unlisten) => unlisten())
    }
  }, [paint])

  const onPointerMove = React.useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      point.current = { x: event.clientX, y: event.clientY }
      if (frame.current) return
      frame.current = requestAnimationFrame(paint)
    },
    [paint],
  )

  React.useEffect(() => {
    const clear = () => {
      if (resizing.current) return
      cancelAnimationFrame(frame.current)
      frame.current = 0
      if (glowRef.current) glowRef.current.style.opacity = "0"
    }
    window.addEventListener("blur", clear)
    return () => window.removeEventListener("blur", clear)
  }, [])

  const onPointerLeave = React.useCallback(() => {
    if (resizing.current) return
    cancelAnimationFrame(frame.current)
    frame.current = 0
    if (glowRef.current) glowRef.current.style.opacity = "0"
  }, [])

  const holdResize = React.useCallback(() => {
    const box = panelRef.current?.getBoundingClientRect()
    if (box) {
      grabbed.current = nearestEdge(
        point.current.x - box.left,
        point.current.y - box.top,
        box,
      )
    }
    resizing.current = true
    if (!frame.current) frame.current = requestAnimationFrame(paint)
  }, [paint])

  const releaseResize = React.useCallback(() => {
    resizing.current = false
    if (!frame.current) frame.current = requestAnimationFrame(paint)
  }, [paint])

  return {
    glowRef,
    panelRef,
    onPointerMove,
    onPointerLeave,
    holdResize,
    releaseResize,
  }
}
