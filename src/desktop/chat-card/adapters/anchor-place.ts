import { placeChatCard, type CardAnchor, type CardPlace } from "../model/chat-card-place"
import type { PointedChat } from "./watch-chat-cards"

const right = (rects: Iterable<DOMRect>) =>
  Math.max(...Array.from(rects, (rect) => rect.right))

function anchorOf({ anchor, place, pointer }: PointedChat): CardAnchor {
  const at = anchor.getBoundingClientRect()
  if (place === "pointer") {
    const title = anchor.querySelector(".desktop-list-row-label") ?? anchor
    const words = document.createRange()
    words.selectNodeContents(title)
    return {
      place,
      at,
      pointer,
      titleRight: Math.min(
        words.getBoundingClientRect().right,
        title.getBoundingClientRect().right,
      ),
    }
  }
  if (place !== "text") return { place, at }
  const block = anchor.closest("ul, ol, p, table") ?? anchor
  const words = document.createRange()
  words.selectNodeContents(block)
  return {
    place,
    at,
    textRight: Math.max(at.right, right(words.getClientRects())),
    linksRight: right(
      Array.from(block.querySelectorAll("[data-chat-card]"), (link) =>
        link.getBoundingClientRect(),
      ).concat(at),
    ),
  }
}

export function placeBeside(shown: PointedChat, card: HTMLElement): CardPlace | null {
  return placeChatCard(
    anchorOf(shown),
    { width: card.offsetWidth, height: card.offsetHeight },
    { width: innerWidth, height: innerHeight },
  )
}
