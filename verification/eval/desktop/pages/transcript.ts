import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { waitFor } from "../../src/index.ts"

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

export async function jumpRestsAboveComposer(
  pane: Locator,
  abort: AbortSignal,
): Promise<void> {
  const box = await pane.locator(".workspace-transcript").boundingBox()
  assert.ok(box, "transcript has bounding box")
  await pane.page().mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await pane.page().mouse.wheel(0, -600)
  const jump = pane.locator(".workspace-jump:not([data-hidden])")
  await waitFor(
    () => jump.count(),
    (count) => count === 1,
    abort,
    "jump-to-latest button to show when scrolled up",
  )
  await waitFor(
    () =>
      jump.evaluate((button) => {
        const at = button.getBoundingClientRect()
        const composer = button
          .closest(".workspace-pane")
          ?.querySelector(".workspace-dock .desktop-composer")
          ?.getBoundingClientRect()
        const hit = document.elementFromPoint(
          at.left + at.width / 2,
          at.top + at.height / 2,
        )
        const gap = composer ? Math.round(composer.top - at.bottom) : -1
        return gap === 12 && Boolean(hit?.closest(".workspace-jump"))
      }),
    (clear) => clear,
    abort,
    "jump-to-latest button to come to rest 12 px above the composer",
  )
  await jump.click()
  await waitFor(
    () => jump.count(),
    (count) => count === 0,
    abort,
    "jump-to-latest button to hide after clicking",
  )
}
