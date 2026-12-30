// @vitest-environment jsdom
import * as React from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import { useWatchedRow } from "./watched-row"

function Rows({ told }: { told: (row: string | null) => void }) {
  const scroller = React.useRef<HTMLDivElement>(null)
  told(useWatchedRow(scroller, true))
  return (
    <div ref={scroller}>
      {["one", "two"].map((row) => (
        <div key={row} data-virtual-row data-key={row}>
          <video />
        </div>
      ))}
    </div>
  )
}

it("[CHATVIDEO-008|test|starting-another-video-lets-the-first-go] only the row of the video started last is watched", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const container = document.createElement("div")
  const root = createRoot(container)
  let watched: string | null = null
  await React.act(async () => root.render(<Rows told={(row) => (watched = row)} />))
  expect(watched).toBeNull()
  const [first, second] = container.querySelectorAll("video")
  await React.act(async () => first?.dispatchEvent(new Event("play")))
  expect(watched).toBe("one")
  await React.act(async () => second?.dispatchEvent(new Event("play")))
  expect(watched).toBe("two")
  await React.act(async () => root.unmount())
})
