export function bringTo(target: Range | Element, under: number) {
  const place = target instanceof Range ? target.startContainer.parentElement : target
  const scroller = place?.closest(".settings-scroll")
  if (!scroller) return
  const top = target.getBoundingClientRect().top - scroller.getBoundingClientRect().top
  scroller.scrollTo(0, scroller.scrollTop + top - under)
}

export function rangesOf(root: Element, words: string): readonly Range[] {
  const found: Range[] = []
  const wanted = words.toLowerCase()
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walk.nextNode(); node; node = walk.nextNode()) {
    const text = (node.nodeValue ?? "").toLowerCase()
    if (text.length !== node.nodeValue?.length) continue
    for (
      let at = text.indexOf(wanted);
      at >= 0;
      at = text.indexOf(wanted, at + wanted.length)
    ) {
      const range = new Range()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      found.push(range)
    }
  }
  return found
}

export function highlight(name: string, ranges: readonly Range[]) {
  if (!("highlights" in CSS)) return
  if (ranges.length > 0) CSS.highlights.set(name, new Highlight(...ranges))
  else CSS.highlights.delete(name)
}
