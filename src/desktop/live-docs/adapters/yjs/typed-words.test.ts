import { expect, it } from "vitest"
import * as Y from "yjs"
import { typedWords } from "./typed-words"

function typing(act: (text: Y.Text, doc: Y.Doc) => void) {
  const doc = new Y.Doc()
  const text = doc.getText("words")
  text.insert(0, "Saved before. ")
  const updates: Uint8Array[] = []
  doc.on("update", (update: Uint8Array) => updates.push(update))
  act(text, doc)
  return updates
}

it("[DOCWIRE-010|test|the-words] gives the words in the order they were typed, without what was deleted again", () => {
  const updates = typing((text) => {
    for (const letter of "See you there") text.insert(text.length, letter)
    text.delete(text.length - 5, 5)
    text.insert(text.length, "soon")
  })
  expect(typedWords(updates)).toBe("See you soon")
})

it("[DOCWIRE-010|test|the-words] puts what was typed in different places on lines of its own", () => {
  const updates = typing((text) => {
    text.insert(text.length, "at the end")
    text.insert(0, "at the start")
  })
  expect(typedWords(updates)).toBe("at the end\nat the start")
})

it("[DOCWIRE-010|test|the-words] gives nothing when things were only deleted", () => {
  expect(typedWords(typing((text) => text.delete(0, 3)))).toBe("")
})

it("[DOCWIRE-010|test|the-words] leaves out only the part that can't be read", () => {
  const updates = typing((text) => text.insert(text.length, "Still here"))
  expect(typedWords([Uint8Array.of(9, 9, 9), ...updates])).toBe("Still here")
})

it.each([
  [5, 6],
  [6, 5],
])(
  "[DOCWIRE-010|test|the-words] keeps the order in which it was typed when the document was joined again (writer %i, then %i)",
  (first, second) => {
    const updates = typing((text, doc) => {
      doc.clientID = first
      text.insert(text.length, "Meet at nine. ")
      doc.clientID = second
      for (const letter of "Bring a coat.") text.insert(text.length, letter)
    })
    expect(typedWords(updates)).toBe("Meet at nine. \nBring a coat.")
  },
)
