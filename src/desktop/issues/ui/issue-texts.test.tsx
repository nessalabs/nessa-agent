// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { DescriptionCut, WholeComment } from "./issue-texts"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

describe("issue texts a read cut short", () => {
  it("says a description was cut, and nothing when it was not", () => {
    act(() => root.render(<DescriptionCut cut />))
    expect(host.querySelector("[data-description-cut]")?.textContent).toContain("GitHub")
    act(() => root.render(<DescriptionCut cut={undefined} />))
    expect(host.querySelector("[data-description-cut]")).toBeNull()
  })

  it("shows a cut comment's preview and reads the rest on request", async () => {
    let asked = 0
    act(() =>
      root.render(
        <WholeComment
          preview="the start"
          read={async () => {
            asked += 1
            return "the start and the rest"
          }}
          render={(text) => <span data-text>{text}</span>}
        />,
      ),
    )
    expect(host.querySelector("[data-text]")?.textContent).toBe("the start")
    await act(async () => {
      host.querySelector<HTMLButtonElement>("[data-whole-comment]")?.click()
    })
    expect(asked).toBe(1)
    expect(host.querySelector("[data-text]")?.textContent).toBe("the start and the rest")
    expect(host.querySelector("[data-whole-comment]")).toBeNull()
  })

  it("says the rest could not be read and offers it again", async () => {
    act(() =>
      root.render(
        <WholeComment
          preview="the start"
          read={() => Promise.reject(new Error("refused"))}
          render={(text) => <span>{text}</span>}
        />,
      ),
    )
    await act(async () => {
      host.querySelector<HTMLButtonElement>("[data-whole-comment]")?.click()
    })
    expect(host.textContent).toContain("The rest could not be read.")
    expect(host.querySelector("[data-whole-comment]")).not.toBeNull()
  })
})
