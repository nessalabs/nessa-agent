;(() => {
  if (window.top !== window) return
  const blue = "#0a84ff"
  const marker = "data-nessa-point"
  const most = { html: 1800, value: 160, name: 80, label: 60, selector: 400, style: 120 }
  const reader = (proto, name) => {
    const { get } = Object.getOwnPropertyDescriptor(proto, name)
    return (node) => get.call(node)
  }
  const childrenOf = reader(Element.prototype, "children")
  const attributesOf = reader(Element.prototype, "attributes")
  const classesOf = reader(Element.prototype, "classList")
  const tagOf = reader(Element.prototype, "localName")
  const parentOf = reader(Node.prototype, "parentElement")
  const firstOf = reader(Node.prototype, "firstChild")
  const nextOf = reader(Node.prototype, "nextSibling")
  const born = `${Math.round(performance.timeOrigin)}`
  let board = null
  let picks = []
  let keep = []
  let pointer = null
  let hovered = null
  let dirty = false
  let asked = 0
  const whole = (text) => text.replace(/[\uD800-\uDFFF]/gu, "\uFFFD")
  const short = (text, limit) => {
    const line = whole(String(text ?? "").replace(/\s+/g, " ").trim())
    const letters = [...line.slice(0, limit * 2)]
    return letters.length <= limit && line.length <= limit * 2
      ? line
      : `${letters.slice(0, limit - 1).join("")}…`
  }
  const typed = (element) =>
    element.isContentEditable === true ||
    ["textarea", "select", "script", "style"].includes(tagOf(element))
  const wordsOf = (element) => {
    let words = ""
    const visit = (node) => {
      if (words.length > 2000) return
      if (node.nodeType === 3) words += node.data.slice(0, 2000)
      else if (node.nodeType === 1 && node !== board?.host && !typed(node))
        for (let child = firstOf(node); child; child = nextOf(child)) visit(child)
    }
    visit(element)
    return words
  }
  const styled = (element, styles) => {
    for (const [name, value] of Object.entries(styles))
      element.style.setProperty(name, value, "important")
    return element
  }
  const piece = (styles) =>
    styled(document.createElement("div"), {
      all: "initial",
      position: "fixed",
      "box-sizing": "border-box",
      "pointer-events": "none",
      display: "none",
      ...styles,
    })
  const outline = () =>
    piece({
      border: `2px solid ${blue}`,
      "border-radius": "3px",
      background: "rgba(10, 132, 255, 0.12)",
    })
  const raise = () => {
    if (!board.host.isConnected) (document.body ?? document.documentElement).append(board.host)
    try {
      if (board.host.matches(":popover-open")) board.host.hidePopover()
      board.host.showPopover()
    } catch {
      return
    }
  }
  const under = (x, y, root = document) => {
    const found = root
      .elementsFromPoint(x, y)
      .find((each) => each !== board?.host && root.contains(each))
    if (!found) return null
    return (found.shadowRoot && under(x, y, found.shadowRoot)) || found
  }
  const labelOf = (element) => {
    const tag = tagOf(element)
    const id = element.getAttribute("id")
    const named = id
      ? `#${id}`
      : [...classesOf(element)]
          .slice(0, 2)
          .map((each) => `.${each}`)
          .join("")
    return short(`${tag}${named}`, most.label)
  }
  const kinds = {
    __proto__: null,
    a: "link",
    img: "image",
    p: "paragraph",
    textarea: "text field",
    select: "menu",
    nav: "navigation",
    ul: "list",
    ol: "list",
    li: "list item",
    h1: "heading",
    h2: "heading",
    h3: "heading",
    h4: "heading",
    h5: "heading",
    h6: "heading",
  }
  const presses = ["button", "submit", "reset", "image"]
  const kindOf = (element) => {
    if (tagOf(element) === "input") {
      if (presses.includes(element.type)) return "button"
      if (["checkbox", "radio", "range"].includes(element.type)) return element.type
      return "text field"
    }
    return element.getAttribute("role") || kinds[tagOf(element)] || tagOf(element)
  }
  const nameOf = (element) => {
    for (const name of ["aria-label", "alt", "placeholder", "title"]) {
      const said = short(element.getAttribute(name), most.name)
      if (said) return said
    }
    if (tagOf(element) === "input")
      return presses.includes(element.type) ? short(element.value, most.name) : ""
    return short(wordsOf(element), most.name)
  }
  const alone = (root, selector) => {
    try {
      return root.querySelectorAll(selector).length === 1
    } catch {
      return false
    }
  }
  const selectorOf = (element) => {
    const root = element.getRootNode()
    const steps = []
    for (let at = element; at && at.nodeType === 1; at = parentOf(at)) {
      const own = at.getAttribute("id")
      const id = own ? `#${CSS.escape(own)}` : ""
      if (id && alone(root, id)) {
        steps.unshift(id)
        break
      }
      const like = parentOf(at)
        ? [...childrenOf(parentOf(at))].filter((each) => tagOf(each) === tagOf(at))
        : []
      const tag = CSS.escape(tagOf(at))
      steps.unshift(like.length > 1 ? `${tag}:nth-of-type(${like.indexOf(at) + 1})` : tag)
      if (alone(root, steps.join(" > "))) break
    }
    const own = steps.join(" > ")
    return root.host ? `${selectorOf(root.host)} (shadow root) ${own}` : own
  }
  const plain = {
    __proto__: null,
    display: "",
    position: "static",
    margin: "0px",
    padding: "0px",
    gap: "normal",
    "flex-direction": "row",
    "justify-content": "normal",
    "align-items": "normal",
    "grid-template-columns": "none",
    color: "",
    "background-color": "rgba(0, 0, 0, 0)",
    "background-image": "none",
    "border-width": "0px",
    "border-color": null,
    "border-radius": "0px",
    "box-shadow": "none",
    opacity: "1",
    "font-family": "",
    "font-size": "",
    "font-weight": "",
    "line-height": "normal",
    "text-align": "start",
    overflow: "visible",
    "z-index": "auto",
    transform: "none",
  }
  const stylesOf = (element) => {
    const now = getComputedStyle(element)
    const bordered = now.getPropertyValue("border-width") !== "0px"
    return Object.entries(plain)
      .filter(([name, usual]) => {
        const value = now.getPropertyValue(name)
        return value && (usual === null ? bordered : value !== usual)
      })
      .map(([name]) => `${name}: ${short(now.getPropertyValue(name), most.style)}`)
      .join("; ")
  }
  const secret = (element, name) =>
    name === "nonce" ||
    name === "srcdoc" ||
    name === marker ||
    (name === "value" && tagOf(element) === "input" && !presses.includes(element.type))
  const quoted = (text) => text.replace(/&/g, "&amp;").replace(/"/g, "&quot;")
  const htmlOf = (element) => {
    let room = most.html
    let written = ""
    const write = (text) => {
      if (room <= 0) return
      written += text.length > room ? `${text.slice(0, room)}…` : text
      room -= text.length
    }
    const visit = (node) => {
      if (room <= 0) return
      if (node.nodeType === 3) {
        write(node.data.slice(0, most.html).replace(/\s+/g, " ").replace(/</g, "&lt;"))
        return
      }
      if (node.nodeType !== 1 || node === board?.host) return
      const tag = tagOf(node)
      const attributes = [...attributesOf(node)]
        .filter(({ name }) => !secret(node, name))
        .map(({ name, value }) => ` ${name}="${quoted(short(value, most.value))}"`)
      write(`<${tag}${attributes.join("")}>`)
      if (tag !== "select" && typed(node)) {
        if (firstOf(node)) write("…")
      } else
        for (let child = firstOf(node); child && room > 0; child = nextOf(child))
          visit(child)
      if (!/^(input|img|br|hr|meta|link|source|area|col|embed|wbr)$/.test(tag))
        write(`</${tag}>`)
    }
    visit(element)
    return whole(written)
  }
  const describe = (id, element, { x, y }) => {
    const box = element.getBoundingClientRect()
    return {
      id,
      x: x / innerWidth,
      y: y / innerHeight,
      kind: short(kindOf(element), most.label),
      name: nameOf(element),
      label: labelOf(element),
      selector: short(selectorOf(element), most.selector),
      width: Math.round(box.width),
      height: Math.round(box.height),
      styles: stylesOf(element),
      html: htmlOf(element),
    }
  }
  const settled = () => picks.every(({ id }) => keep.includes(id))
  const pick = (event) => {
    if (!settled()) return
    const element = under(event.clientX, event.clientY)
    if (!element) return
    const id = `${born}-${++asked}`
    picks = [
      ...picks,
      {
        id,
        element,
        answer: describe(id, element, { x: event.clientX, y: event.clientY }),
      },
    ]
    element.setAttribute(marker, "")
    hovered = null
    pointer = null
    draw()
  }
  const place = (element, { left, top, width, height }) =>
    styled(element, {
      display: "block",
      left: `${left}px`,
      top: `${top}px`,
      width: `${width}px`,
      height: `${height}px`,
    })
  const hide = (element) => styled(element, { display: "none" })
  const drawLabel = (element, box) => {
    board.label.textContent = labelOf(element)
    styled(board.label, { display: "block" })
    const { offsetWidth: width, offsetHeight: height } = board.label
    const above = box.top - height - 4
    const top = above >= 2 ? above : Math.min(box.bottom + 4, innerHeight - height - 2)
    styled(board.label, {
      left: `${Math.max(2, Math.min(box.left, innerWidth - width - 2))}px`,
      top: `${Math.max(2, top)}px`,
    })
  }
  const drawPins = () => {
    while (board.pins.length < picks.length) {
      const pin = piece({
        width: "22px",
        height: "22px",
        "border-radius": "11px",
        border: "2px solid #fff",
        background: blue,
        color: "#fff",
        font: "600 12px/18px system-ui, sans-serif",
        "text-align": "center",
        "box-shadow": "0 1px 4px rgba(0, 0, 0, 0.35)",
      })
      board.pins.push(pin)
      board.root.append(pin)
    }
    let chosen = null
    board.pins.forEach((pin, at) => {
      const picked = picks[at]
      if (!picked?.element.isConnected) return hide(pin)
      const kept = keep.indexOf(picked.id)
      if (kept < 0) chosen = picked.element
      const box = picked.element.getBoundingClientRect()
      pin.textContent = `${kept < 0 ? keep.length + 1 : kept + 1}`
      styled(pin, {
        display: "block",
        left: `${Math.max(2, Math.min(box.left - 11, innerWidth - 24))}px`,
        top: `${Math.max(2, Math.min(box.top - 11, innerHeight - 24))}px`,
      })
    })
    if (chosen) place(board.chosen, chosen.getBoundingClientRect())
    else hide(board.chosen)
  }
  const draw = () => {
    if (!board) return
    if (dirty) {
      dirty = false
      hovered = pointer && settled() ? under(pointer.x, pointer.y) : null
    }
    if (hovered?.isConnected) {
      const box = hovered.getBoundingClientRect()
      place(board.over, box)
      drawLabel(hovered, box)
    } else {
      hide(board.over)
      hide(board.label)
    }
    drawPins()
  }
  const follow = () => {
    if (!board) return
    draw()
    board.frame = requestAnimationFrame(follow)
  }
  const scrollerAt = (x, y, across, down) => {
    for (let at = under(x, y); at; at = parentOf(at) ?? at.getRootNode().host) {
      if (at === document.scrollingElement || at === document.body) return null
      const { overflowX, overflowY } = getComputedStyle(at)
      const scrolls = (way) => way === "auto" || way === "scroll"
      const moves = (now, seen, all, by) => (by < 0 ? now > 0 : by > 0 && now + seen < all - 1)
      if (
        (scrolls(overflowY) && moves(at.scrollTop, at.clientHeight, at.scrollHeight, down)) ||
        (scrolls(overflowX) && moves(at.scrollLeft, at.clientWidth, at.scrollWidth, across))
      )
        return at
    }
    return null
  }
  const wheeled = (event) => {
    dirty = true
    if (event.ctrlKey) return
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? innerHeight : 1
    const [across, down] = [event.deltaX * unit, event.deltaY * unit]
    const box = scrollerAt(event.clientX, event.clientY, across, down)
    if (!box) return
    event.preventDefault()
    box.scrollBy({ left: across, top: down, behavior: "instant" })
  }
  const scrolled = () => {
    dirty = true
  }
  const left = () => {
    pointer = null
    dirty = true
  }
  const moved = (event) => {
    if (!board || !event.isTrusted) return
    event.stopImmediatePropagation()
    pointer = { x: event.clientX, y: event.clientY }
    dirty = true
    if (event.composedPath()[0] !== board.host && !board.raised) {
      board.raised = true
      raise()
    }
  }
  const swallowed = (event) => {
    if (!board || !event.isTrusted) return
    event.preventDefault()
    event.stopImmediatePropagation()
    if (event.type === "pointerdown" && event.button === 0) pick(event)
  }
  window.addEventListener("pointermove", moved, true)
  for (const kind of [
    "pointerdown",
    "pointerup",
    "mousedown",
    "mouseup",
    "click",
    "dblclick",
    "auxclick",
    "contextmenu",
  ])
    window.addEventListener(kind, swallowed, true)
  const open = () => {
    if (board) return
    const host = styled(document.createElement("nessa-point"), {
      all: "initial",
      display: "block",
      position: "fixed",
      inset: "0",
      width: "100vw",
      height: "100vh",
      "max-width": "none",
      "max-height": "none",
      margin: "0",
      border: "0",
      padding: "0",
      background: "transparent",
      cursor: "crosshair",
      "z-index": "2147483647",
    })
    host.setAttribute("popover", "manual")
    host.setAttribute("aria-hidden", "true")
    const root = host.attachShadow({ mode: "closed" })
    const label = piece({
      padding: "2px 6px",
      "border-radius": "4px",
      background: blue,
      color: "#fff",
      font: "500 11px/16px ui-monospace, Menlo, monospace",
      "white-space": "nowrap",
    })
    board = { host, root, over: outline(), chosen: outline(), label, pins: [], raised: false, frame: 0 }
    root.append(board.over, board.chosen, label)
    raise()
    window.addEventListener("wheel", wheeled, { capture: true, passive: false })
    window.addEventListener("scroll", scrolled, { capture: true, passive: true })
    document.documentElement.addEventListener("pointerleave", left)
    follow()
  }
  const close = () => {
    if (!board) return
    cancelAnimationFrame(board.frame)
    for (const { element } of picks) element.removeAttribute(marker)
    window.removeEventListener("wheel", wheeled, { capture: true })
    window.removeEventListener("scroll", scrolled, { capture: true })
    document.documentElement.removeEventListener("pointerleave", left)
    board.host.remove()
    board = null
    picks = []
    keep = []
    pointer = null
    hovered = null
  }
  window.addEventListener("pagehide", close)
  globalThis.nessaPoint = (on, held, taken) => {
    if (!on) {
      close()
      return null
    }
    open()
    board.raised = false
    if (!board.host.isConnected) raise()
    keep = held
    for (const pick of picks)
      if (pick.answer && (pick.id === taken || keep.includes(pick.id))) {
        pick.answer = null
        pick.element.removeAttribute(marker)
      }
    picks = picks.filter(({ id, answer }) => answer || keep.includes(id))
    draw()
    return picks.find(({ answer }) => answer)?.answer ?? null
  }
})()
