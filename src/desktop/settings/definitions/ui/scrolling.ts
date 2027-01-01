export function bringTo(target: Range | Element, under: number) {
  const place = target instanceof Range ? target.startContainer.parentElement : target
  const scroller = place?.closest(".settings-scroll")
  if (!scroller) return
  const top = target.getBoundingClientRect().top - scroller.getBoundingClientRect().top
  scroller.scrollTo(0, scroller.scrollTop + top - under)
}

function lowered(whole: string) {
  const simple = whole.toLowerCase()
  if (simple.length === whole.length) return { text: simple, placeOf: (at: number) => at }
  let text = ""
  const places: number[] = []
  let from = 0
  for (const letter of whole) {
    const low = letter.toLowerCase()
    for (let at = 0; at < low.length; at += 1)
      places.push(from + Math.min(at, letter.length - 1))
    text += low
    from += letter.length
  }
  return { text, placeOf: (at: number) => places[at] }
}

export function rangesOf(root: Element, words: string): readonly Range[] {
  const found: Range[] = []
  const wanted = words.toLowerCase()
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walk.nextNode(); node; node = walk.nextNode()) {
    const { text, placeOf } = lowered(node.nodeValue ?? "")
    for (
      let at = text.indexOf(wanted);
      at >= 0;
      at = text.indexOf(wanted, at + wanted.length)
    ) {
      const range = new Range()
      range.setStart(node, placeOf(at))
      range.setEnd(node, placeOf(at + wanted.length - 1) + 1)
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
