export function readAppCaption(element) {
  const visibility = { opacityProperty: true, visibilityProperty: true }
  if (!element.checkVisibility(visibility)) return null
  const words = document.createTreeWalker(element, NodeFilter.SHOW_TEXT)
  for (let word = words.nextNode(); word; word = words.nextNode()) {
    if (word.data.trim() && !word.parentElement.checkVisibility(visibility)) return null
  }

  const isolated = [...element.querySelectorAll("bdi")]
  const toolName = isolated[0]?.lastChild
  const comma = isolated[0]?.nextSibling
  let commaGap = null
  if (
    toolName instanceof Text &&
    toolName.length &&
    comma instanceof Text &&
    comma.data.startsWith(",")
  ) {
    const range = document.createRange()
    range.setStart(toolName, toolName.length - 1)
    range.setEnd(toolName, toolName.length)
    const toolGlyph = range.getBoundingClientRect()
    range.setStart(comma, 0)
    range.setEnd(comma, 1)
    const commaGlyph = range.getBoundingClientRect()
    if (toolGlyph.bottom > commaGlyph.top && commaGlyph.bottom > toolGlyph.top)
      commaGap = Math.abs(commaGlyph.left - toolGlyph.right)
  }
  return {
    text: element.innerText,
    names: isolated.map((name) => name.textContent),
    commaGap,
    commaAttached: commaGap !== null && commaGap <= 1,
  }
}
