import type { Locator } from "playwright"

export async function isAtEnd(transcript: Locator): Promise<boolean> {
  if ((await transcript.count()) === 0) return false
  return transcript.evaluate(
    (element) => element.scrollHeight - element.scrollTop - element.clientHeight < 2,
  )
}

export const selectWords = (pane: Locator, reply: string, words: string): Promise<void> =>
  selectWordsIn(
    pane.locator('[data-role="agent"] p').filter({ hasText: reply }).first(),
    words,
  )

export const selectWordsIn = (prose: Locator, words: string): Promise<void> =>
  prose.evaluate((prose, wanted) => {
    const walker = prose.ownerDocument.createTreeWalker(prose, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const at = (node.textContent ?? "").indexOf(wanted)
      if (at < 0) continue
      const range = prose.ownerDocument.createRange()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      const selection = prose.ownerDocument.getSelection()
      selection?.removeAllRanges()
      selection?.addRange(range)
      prose.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }))
      return
    }
    throw new Error("the words are not in the reply")
  }, words)
