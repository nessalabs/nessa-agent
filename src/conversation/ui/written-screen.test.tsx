// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, it } from "vitest"

import { WithScreens } from "./written-screen"

const shown = (text: string, isWriting = false) => {
  const chat = document.createElement("div")
  chat.innerHTML = renderToStaticMarkup(
    <WithScreens
      text={text}
      isWriting={isWriting}
      words={(words, isLast) => <p data-writing={isLast}>{words}</p>}
    />,
  )
  return chat
}

it("[ONSCREEN-043|test|picture-in-the-chat] the chat shows a picture of a block with its words, between the words around it", () => {
  const text =
    "Look.\n```screen\nsay A house.\nline red 1,9 5,1 9,9\nbox 2,9 8,20 | Door\npoint 5,5\n```\nDone."
  const chat = shown(text)
  const picture = chat.querySelector("svg[aria-label='What Nessa drew on the screen']")
  expect(picture?.querySelectorAll("g")).toHaveLength(2)
  expect(chat.textContent).toBe("Look.DoorA house.Done.")
})

it("[ONSCREEN-043|test|no-lines-while-written] shows no line of it while it is written, and nothing for one that only points", () => {
  expect(shown("Look.\n```screen\nsay A ho\nline 1,1 2", true).textContent).toBe(
    "Look.A ho",
  )
  expect(shown("```screen\npoint 5,5\n```").textContent).toBe("")
  const sign =
    "```screen\nsign Uptown\nstop Q #FCCC0A | 96 St | 4 min\n```\n```screen\nsay When?\nchoice Now\n```"
  expect(shown(sign).textContent).toBe("UptownQ96 St4 minWhen?Now")
})

it("[ONSCREEN-043|test|same-words-stay] the words of an answer stay the same elements when it is finished", () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })
  const chat = document.createElement("div")
  const root = createRoot(chat)
  const show = (text: string, isWriting: boolean) =>
    act(() =>
      root.render(
        <WithScreens
          text={text}
          isWriting={isWriting}
          words={(words) => <p>{words}</p>}
        />,
      ),
    )
  show("Plain", true)
  const words = chat.querySelector("p")
  show("Plain words.", false)
  expect(chat.querySelector("p")).toBe(words)
  expect(words?.textContent).toBe("Plain words.")
  act(() => root.unmount())
})

it("[ONSCREEN-043|test|labels-stay-in] every label is inside the picture, wherever its stroke is", () => {
  const label = "Share this document now!"
  for (const kind of ["circle", "underline", "arrow"])
    for (const x of [0, 300, 700, 960])
      for (const y of [0, 500, 960]) {
        const lines = `line 0,0 1000,1000\n${kind} ${x},${y} ${x + 40},${y + 40} | ${label}`
        const words = shown(`\`\`\`screen\n${lines}\n\`\`\``).querySelector("text")
        const at = Number(words?.getAttribute("x"))
        expect(at).toBeGreaterThan(0)
        expect(at + label.length * 13.2).toBeLessThan(544)
        expect(Number(words?.getAttribute("y"))).toBeLessThan(300)
      }
})
