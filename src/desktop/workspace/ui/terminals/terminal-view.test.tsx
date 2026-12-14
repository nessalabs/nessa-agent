// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import type { TerminalFit, TerminalSource } from "../../application/ports"
import { TerminalSourceProvider } from "./terminal-source"
import { TerminalView } from "./terminal-view"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const drawn = vi.hoisted(() => ({
  onFit: undefined as ((fit: TerminalFit) => void) | undefined,
  onFocusView: undefined as ((fit: TerminalFit) => void) | undefined,
}))

vi.mock("@nessa-ui/react/terminal", () => ({
  Terminal: (props: {
    onFit: (fit: TerminalFit) => void
    onFocusView: (fit: TerminalFit) => void
  }) => {
    drawn.onFit = props.onFit
    drawn.onFocusView = props.onFocusView
    return null
  },
}))

afterEach(() => {
  document.body.replaceChildren()
})

function fakeSource() {
  const sent: string[] = []
  const source = {
    follow: () => () => {},
    view: () => ({
      subscribe: () => () => {},
      fit: (fit: TerminalFit) => sent.push(`fit ${fit.cols}x${fit.rows}`),
      focus: (fit: TerminalFit) => sent.push(`focus ${fit.cols}x${fit.rows}`),
      input: () => {},
      history: () => {},
      release: () => {},
    }),
  } as unknown as TerminalSource
  return { source, sent }
}

async function mount(source: TerminalSource, ownsSize?: boolean) {
  const host = document.createElement("div")
  document.body.append(host)
  const root: Root = createRoot(host)
  const render = (owns?: boolean) =>
    act(async () =>
      root.render(
        <TerminalSourceProvider source={source}>
          <TerminalView terminalId="t1" label="zsh" ownsSize={owns} />
        </TerminalSourceProvider>,
      ),
    )
  await render(ownsSize)
  return render
}

it("a view that does not own the size reports its fit as a fit", async () => {
  const { source, sent } = fakeSource()
  await mount(source)
  drawn.onFit?.({ cols: 120, rows: 40 })
  expect(sent).toEqual(["fit 120x40"])
})

it("a view that owns the size claims it with its first fit and resizes it with later fits", async () => {
  const { source, sent } = fakeSource()
  await mount(source, true)
  drawn.onFit?.({ cols: 80, rows: 24 })
  drawn.onFit?.({ cols: 90, rows: 30 })
  expect(sent).toEqual(["focus 80x24", "fit 90x30"])
})

it("a view that takes the size back claims its last fit again", async () => {
  const { source, sent } = fakeSource()
  const render = await mount(source, true)
  drawn.onFit?.({ cols: 160, rows: 50 })
  await render(false)
  drawn.onFocusView?.({ cols: 160, rows: 50 })
  drawn.onFit?.({ cols: 150, rows: 48 })
  await render(true)
  expect(sent).toEqual(["focus 160x50", "focus 160x50", "fit 150x48", "focus 150x48"])
})

it("a view never measured claims nothing when it takes the size", async () => {
  const { source, sent } = fakeSource()
  const render = await mount(source, false)
  await render(true)
  expect(sent).toEqual([])
})
