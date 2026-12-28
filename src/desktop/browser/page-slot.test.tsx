// @vitest-environment jsdom
import { act, useEffect, useRef } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import { BrowserRuntimeProvider } from "./browser-runtime"
import { PageSlot, SlottedPage } from "./page-slot"

let mounts = 0
let ends = 0

function Page({ pane }: { pane: number | null }) {
  const typed = useRef<HTMLInputElement>(null)
  useEffect(() => {
    mounts += 1
    return () => {
      ends += 1
    }
  }, [])
  return (
    <section data-page="" data-pane={pane ?? "none"}>
      <input ref={typed} aria-label="Typed" />
    </section>
  )
}

function Window({ slots, open = true }: { slots: readonly number[]; open?: boolean }) {
  return (
    <BrowserRuntimeProvider>
      {slots.map((pane) => (
        <article key={pane} data-pane-box={pane}>
          <PageSlot pageId="web:1" pane={pane} multi={slots.length > 1} />
        </article>
      ))}
      {open ? (
        <SlottedPage pageId="web:1">
          {(at) => <Page pane={at ? at.pane : null} />}
        </SlottedPage>
      ) : null}
    </BrowserRuntimeProvider>
  )
}

const root = document.createElement("div")
document.body.append(root)
let app = createRoot(root)
const draw = (element: React.ReactNode) => act(async () => app.render(element))
const boxOf = () =>
  document
    .querySelector("[data-page]")
    ?.closest("[data-pane-box]")
    ?.getAttribute("data-pane-box")

afterEach(async () => {
  await act(async () => app.unmount())
  app = createRoot(root)
  mounts = 0
  ends = 0
})

it("[TABSPLIT-004|component|moves] keeps the page mounted, with what was typed, as it moves between panes", async () => {
  await draw(<Window slots={[1]} />)
  expect(boxOf()).toBe("1")
  const page = document.querySelector("[data-page]")
  const typed = document.querySelector<HTMLInputElement>("input")
  if (typed) typed.value = "half a word"
  await draw(<Window slots={[2]} />)
  expect(boxOf()).toBe("2")
  await draw(<Window slots={[]} />)
  expect(document.querySelector("[data-page]")).toBeNull()
  await draw(<Window slots={[3]} />)
  expect(boxOf()).toBe("3")
  expect(document.querySelector("[data-page]")).toBe(page)
  expect(document.querySelector<HTMLInputElement>("input")?.value).toBe("half a word")
  expect([mounts, ends]).toEqual([1, 0])
})

it("[TABSPLIT-004|component|one-place] draws the page in the newest slot while an old one lingers", async () => {
  await draw(<Window slots={[1]} />)
  await draw(<Window slots={[1, 2]} />)
  expect(boxOf()).toBe("2")
  await draw(<Window slots={[2]} />)
  expect(boxOf()).toBe("2")
  expect(document.querySelectorAll("[data-page]")).toHaveLength(1)
})

it("[TABSPLIT-004|component|closed] leaves nothing in the pane once the page is closed", async () => {
  await draw(<Window slots={[1]} />)
  await draw(<Window slots={[1]} open={false} />)
  expect(document.querySelector("[data-page]")).toBeNull()
  expect(document.querySelector(".browser-page-host")).toBeNull()
  expect([mounts, ends]).toEqual([1, 1])
})
