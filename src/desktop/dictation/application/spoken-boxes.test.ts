import { expect, it } from "vitest"
import { SpokenBoxes } from "./spoken-boxes"

function open(starts: string) {
  const boxes = new SpokenBoxes()
  let text = starts
  const change = (next: string) => {
    text = next
    boxes.changed("box")
  }
  const close = boxes.open("box", {
    name: "a note",
    text: () => text,
    write: change,
    show: () => {},
  })
  const speakAt = (at: number) => boxes.begin("box", boxes.mark("box", at))
  return { boxes, change, close, speakAt, text: () => text }
}

it("[DICTATE-005|unit|words-land-in-the-box] puts the words at the end once the text has changed", () => {
  const { boxes, change, speakAt, text } = open("Ship it.")
  speakAt(0)
  change("Ship it now.")
  boxes.end("box", "On Monday.")
  expect(text()).toBe("Ship it now. On Monday.")
})

it("[DICTATE-005|unit|escape-cancels-first] brings cancelled words back only while the text is as it was", () => {
  const { boxes, change, speakAt, text } = open("Ship it.")
  speakAt(8)
  boxes.cancel("box", "On Monday.")
  change("Something else.")
  change("Ship it.")
  expect(boxes.undo("box")).toBeNull()
  expect(text()).toBe("Ship it.")
  speakAt(8)
  boxes.cancel("box", "On Monday.")
  expect(boxes.undo("box")).toBe(8)
  expect(text()).toBe("Ship it. On Monday.")
  expect(boxes.undo("box")).toBeNull()
})

it("[DICTATE-005|unit|closing-cancels] writes nothing into a box that has closed", () => {
  const { boxes, close, speakAt, text } = open("Ship it.")
  speakAt(8)
  close()
  boxes.end("box", "On Monday.")
  expect(text()).toBe("Ship it.")
  expect(boxes.speaking()).toBeNull()
})
