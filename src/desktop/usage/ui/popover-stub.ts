export function stubPopover(): () => void {
  const proto = HTMLElement.prototype as unknown as Record<string, unknown>
  const was = {
    show: proto.showPopover,
    hide: proto.hidePopover,
    matches: Element.prototype.matches,
  }
  const open = new WeakSet<Element>()
  proto.showPopover = function (this: Element) {
    open.add(this)
  }
  proto.hidePopover = function (this: Element) {
    open.delete(this)
  }
  Element.prototype.matches = function (this: Element, selector: string) {
    return selector === ":popover-open"
      ? open.has(this)
      : was.matches.call(this, selector)
  }
  return () => {
    proto.showPopover = was.show
    proto.hidePopover = was.hide
    Element.prototype.matches = was.matches
  }
}
