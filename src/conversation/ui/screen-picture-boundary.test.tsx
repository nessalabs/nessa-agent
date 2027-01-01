// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"

import { WithScreens } from "./written-screen"

const disk = vi.hoisted(() => ({ isGone: true }))
vi.mock("./screen-picture", async (original) => {
  if (disk.isGone) throw new Error("gone")
  return original<typeof import("./screen-picture")>()
})

const settled = () => act(async () => void (await vi.dynamicImportSettled()))

it("[ONSCREEN-043|test|picture-again] a picture that did not load leaves the words, says so, and shows when tried again", async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
  const said = vi.spyOn(console, "error").mockImplementation(() => {})
  const chat = document.createElement("div")
  const root = createRoot(chat)
  const answer = "Look.\n```screen\nsay A house.\nline 1,1 9,9\n```"
  const show = (key: string) =>
    act(() =>
      root.render(
        <WithScreens
          key={key}
          text={answer}
          isWriting={false}
          words={(words) => <p>{words}</p>}
        />,
      ),
    )
  show("one")
  expect(chat.textContent).toBe("Look.A house.")
  await settled()
  expect(chat.querySelector("p")?.textContent).toBe("Look.")
  expect(chat.querySelector("[role=alert]")?.textContent).toMatch(/^Couldn’t show/)
  expect(said).toHaveBeenCalledWith(
    "[nessa] a screen block in the chat is not shown",
    expect.any(Error),
    expect.anything(),
  )

  expect(chat.textContent).toContain("A house.")

  act(() =>
    root.render(
      <WithScreens
        text={"```screen\npoint 5,5\n```"}
        isWriting={false}
        words={() => null}
      />,
    ),
  )
  await settled()
  expect(chat.textContent).toBe("")
  await show("one")
  await settled()

  disk.isGone = false
  await act(async () => chat.querySelector("button")?.click())
  await settled()
  expect(chat.querySelector("svg")).not.toBeNull()
  expect(chat.querySelector("[role=alert]")).toBeNull()
  await show("two")
  expect(chat.querySelector("svg")).not.toBeNull()
  act(() => root.unmount())
  said.mockRestore()
})
