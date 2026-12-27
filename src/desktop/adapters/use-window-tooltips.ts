import { useEffect } from "react"
import {
  placeTooltip,
  trafficLightsBox,
  type Box,
  type TooltipSide,
} from "../model/tooltip-placement"

export const tooltipRestMs = 1000
export const tooltipWarmMs = 300
function trafficLights(): Box {
  return trafficLightsBox(Number(document.documentElement.dataset.zoom) || 1)
}

function boxOf(target: HTMLElement): DOMRect {
  const drawn =
    getComputedStyle(target).display === "contents" ? target.firstElementChild : null
  return (drawn ?? target).getBoundingClientRect()
}

function menuOpen(target: HTMLElement): boolean {
  const open = '[data-state="open"], [aria-haspopup][aria-expanded="true"]'
  return target.matches(open) || target.querySelector(open) !== null
}

const sides: readonly TooltipSide[] = ["below", "above", "right", "left"]
const sideOf = (value: string | undefined): TooltipSide =>
  sides.find((side) => side === value) ?? "below"

export function useWindowTooltips(): void {
  useEffect(() => {
    const tip = document.createElement("div")
    tip.className = "desktop-tooltip"
    tip.setAttribute("role", "tooltip")
    tip.id = "desktop-tooltip"
    tip.hidden = true
    const label = document.createElement("span")
    const key = document.createElement("span")
    key.className = "desktop-tooltip-shortcut"
    tip.append(label, key)

    let anchor: HTMLElement | null = null
    let pressed: HTMLElement | null = null
    let timer = 0
    let warmUntil = 0

    const show = (target: HTMLElement) => {
      const text = target.dataset.tooltip ?? ""
      if (!target.isConnected || !text || menuOpen(target)) return
      label.textContent = text
      const shortcut = target.dataset.tooltipShortcut ?? ""
      key.textContent = shortcut
      key.hidden = shortcut === ""
      const surface = target.closest<HTMLElement>("[data-surface]")
      const home = surface ?? document.body
      if (tip.parentElement !== home) home.append(tip)
      tip.hidden = false
      const lights =
        surface?.dataset.host === "macos" && surface.dataset.surface === "window"
          ? trafficLights()
          : undefined
      const placed = placeTooltip(
        boxOf(target),
        { width: tip.offsetWidth, height: tip.offsetHeight },
        { width: window.innerWidth, height: window.innerHeight },
        { prefer: sideOf(target.dataset.tooltipSide), avoid: lights },
      )
      tip.dataset.side = placed.side
      tip.style.transform = `translate(${placed.x}px, ${placed.y}px)`
      delete tip.dataset.shown
      void tip.offsetWidth
      tip.dataset.shown = ""
      if (!(target.getAttribute("aria-label") ?? "").includes(text))
        target.setAttribute("aria-describedby", tip.id)
    }

    const hide = () => {
      window.clearTimeout(timer)
      if (tip.hidden && anchor === null) return
      if (anchor?.getAttribute("aria-describedby") === tip.id)
        anchor.removeAttribute("aria-describedby")
      if (!tip.hidden) warmUntil = performance.now() + tooltipWarmMs
      anchor = null
      tip.hidden = true
      delete tip.dataset.shown
    }

    const aim = (target: HTMLElement | null) => {
      if (target === anchor) return
      hide()
      if (!target) return
      anchor = target
      const wait = performance.now() < warmUntil ? 0 : tooltipRestMs
      timer = window.setTimeout(() => {
        if (anchor === target) show(target)
      }, wait)
    }

    const tooltipped = (node: EventTarget | null) =>
      node instanceof Element ? node.closest<HTMLElement>("[data-tooltip]") : null

    const onPointerOver = (event: PointerEvent) => {
      if (event.pointerType === "touch" || event.buttons !== 0) return
      const target = tooltipped(event.target)
      if (target !== pressed) aim(target)
    }
    const onPointerOut = (event: PointerEvent) => {
      const to = event.relatedTarget as Node | null
      if (pressed && !pressed.contains(to)) pressed = null
      if (anchor && !anchor.contains(to)) hide()
    }
    const onPointerDown = (event: PointerEvent) => {
      pressed = tooltipped(event.target)
      hide()
    }
    const onFocusIn = (event: FocusEvent) => {
      const focused = event.target
      if (focused instanceof Element && focused.matches(":focus-visible"))
        aim(tooltipped(focused))
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab" || event.key === "Shift") return
      hide()
    }

    window.addEventListener("pointerover", onPointerOver)
    window.addEventListener("pointerout", onPointerOut)
    window.addEventListener("pointerdown", onPointerDown, true)
    window.addEventListener("focusin", onFocusIn)
    window.addEventListener("focusout", hide)
    window.addEventListener("keydown", onKeyDown, true)
    window.addEventListener("scroll", hide, true)
    window.addEventListener("blur", hide)
    return () => {
      hide()
      window.removeEventListener("pointerover", onPointerOver)
      window.removeEventListener("pointerout", onPointerOut)
      window.removeEventListener("pointerdown", onPointerDown, true)
      window.removeEventListener("focusin", onFocusIn)
      window.removeEventListener("focusout", hide)
      window.removeEventListener("keydown", onKeyDown, true)
      window.removeEventListener("scroll", hide, true)
      window.removeEventListener("blur", hide)
      tip.remove()
    }
  }, [])
}
