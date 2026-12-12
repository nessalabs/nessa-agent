import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import type { ReactNode } from "react"
import { SurfaceLoadFailure } from "./lazy-surface"
import { Card, crashed } from "./surface-failure-card"

async function shown(canvas: HTMLElement, selector: string): Promise<HTMLElement> {
  for (let tries = 0; tries < 100; tries++) {
    const found = canvas.querySelector<HTMLElement>(selector)
    if (found) return found
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error(`${selector} never appeared`)
}

function state(
  error: unknown,
  play: (context: PlayContext) => Promise<void>,
  overlay = false,
): State {
  return { render: (): ReactNode => <Card error={error} overlay={overlay} />, play }
}

export default {
  title: "Window/A part stopped working",
} satisfies Feature

export const Crashed = state(crashed, async ({ canvas, check }) => {
  await shown(canvas, '[data-surface-load="crashed"]')
  const copy = await shown(canvas, "[data-error-copy]")
  check(
    "Offers the details to copy",
    copy.getAttribute("aria-label") === "Copy error details",
  )
})

export const CrashedOverWindow = state(
  crashed,
  async ({ canvas, check }) => {
    await shown(canvas, '[data-surface-place="overlay"]')
    check(
      "Offers the details to copy",
      canvas.querySelector("[data-error-copy]") !== null,
    )
  },
  true,
)

export const DidNotLoad = state(
  new SurfaceLoadFailure("Artifact", new TypeError("Failed to fetch"), () => {}),
  async ({ canvas, check }) => {
    await shown(canvas, '[data-surface-load="failed"]')
    check(
      "Offers the details to copy",
      canvas.querySelector("[data-error-copy]") !== null,
    )
  },
)
