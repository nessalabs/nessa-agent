(() => {
  const declared = [...document.querySelectorAll("link[rel][href]")].reverse()
    .find(link => link.rel.toLowerCase().split(/\s+/).includes("icon"))
  const source = declared?.href || new URL("/favicon.ico", location.origin).href
  const key = Symbol.for("nessa.browser.favicon")
  if (window[key]?.source !== source) {
    const cached = { source, png: null, settled: false }
    window[key] = cached
    const image = new Image()
    image.crossOrigin = "anonymous"
    image.referrerPolicy = "no-referrer"
    image.onerror = () => { cached.settled = true }
    image.onload = () => {
      cached.settled = true
      const canvas = document.createElement("canvas")
      canvas.width = canvas.height = 32
      const scale = 32 / Math.max(image.naturalWidth, image.naturalHeight)
      const width = image.naturalWidth * scale, height = image.naturalHeight * scale
      canvas.getContext("2d").drawImage(image, (32-width)/2, (32-height)/2, width, height)
      cached.png = canvas.toDataURL("image/png")
    }
    if (/^(https?:|data:image\/)/i.test(source)) image.src = source
    else cached.settled = true
  }
  const {png,settled} = window[key]
  const parsed = new Map()
  const read = value => {
    if (!parsed.has(value)) parsed.set(value, parse(value))
    return parsed.get(value)
  }
  const parse = value => {
    const plain = /^rgba?\((\d+), (\d+), (\d+)(?:, ([\d.]+))?\)$/.exec(value)
    if (plain) return [+plain[1], +plain[2], +plain[3], plain[4] === undefined ? 1 : +plain[4]]
    if (!CSS.supports("color", value)) return null
    const canvas = document.createElement("canvas")
    canvas.width = canvas.height = 1
    const pen = canvas.getContext("2d")
    pen.fillStyle = value
    pen.fillRect(0, 0, 1, 1)
    const [r, g, b, a] = pen.getImageData(0, 0, 1, 1).data
    return [r, g, b, a / 255]
  }
  const over = (front, back) => {
    const alpha = front[3] + back[3] * (1 - front[3])
    if (alpha === 0) return [0, 0, 0, 0]
    return [0, 1, 2]
      .map(at => (front[at] * front[3] + back[at] * back[3] * (1 - front[3])) / alpha)
      .concat(alpha)
  }
  const declaredTheme = () => {
    const meta = [...document.querySelectorAll('meta[name="theme-color"]')]
      .find(each => !each.media || matchMedia(each.media).matches)
    const color = meta ? read(meta.content.trim()) : null
    return color && color[3] === 1 ? color : null
  }
  const backdrop = () => {
    const root = getComputedStyle(document.documentElement)
    const clear = root.backgroundImage === "none" && read(root.backgroundColor)?.[3] === 0
    return clear && document.body || document.documentElement
  }
  const shown = document.readyState === "complete" ||
    performance.getEntriesByName("first-contentful-paint").length > 0
  const ground = () => {
    const { colorScheme } = getComputedStyle(document.documentElement)
    const { backgroundImage, backgroundColor } = getComputedStyle(backdrop())
    const color = backgroundImage === "none" ? read(backgroundColor) : null
    if (!color || color[3] === 1) return color
    const scheme = colorScheme === "normal"
      ? document.querySelector('meta[name="color-scheme"]')?.content ?? ""
      : colorScheme
    const dark = /dark/.test(scheme) &&
      (!/light/.test(scheme) || matchMedia("(prefers-color-scheme: dark)").matches)
    return dark || !shown ? null : over(color, [255, 255, 255, 1])
  }
  const picturedGround = () => getComputedStyle(backdrop()).backgroundImage !== "none"
  const fades = element => {
    const found = []
    for (let each = element; each instanceof Element; each = each.parentElement || each.getRootNode().host) {
      const opacity = +getComputedStyle(each).opacity
      if (opacity < 1) found.unshift({ element: each, opacity })
    }
    return found
  }
  const blend = (layers, depth) => {
    let seen = [0, 0, 0, 0]
    for (let next = 0; next < layers.length;) {
      const fade = layers[next].fades[depth]
      let end = next + 1
      let color = layers[next].color
      if (fade) {
        while (layers[end]?.fades[depth]?.element === fade.element) end += 1
        const [r, g, b, a] = blend(layers.slice(next, end), depth + 1)
        color = [r, g, b, a * fade.opacity]
      }
      seen = over(seen, color)
      next = end
    }
    return seen
  }
  const stack = (root, x) => root.elementsFromPoint(x, 1).flatMap(element =>
    element.shadowRoot && root.contains(element)
      ? [...stack(element.shadowRoot, x).filter(each => element.shadowRoot.contains(each)), element]
      : root.contains(element) ? [element] : [])
  const picture = []
  let pictured = false
  const at = x => {
    const painted = backdrop()
    const layers = []
    for (const element of stack(document, x)) {
      if (element === document.documentElement) break
      if (element === painted) continue
      const style = getComputedStyle(element)
      const drawn = style.backgroundImage !== "none" ||
        /^(IMG|VIDEO|CANVAS|IFRAME|OBJECT|EMBED)$/i.test(element.tagName)
      const color = read(style.backgroundColor)
      if (!drawn && color && color[3] === 0) continue
      const faded = fades(element)
      if (faded.some(each => each.opacity === 0)) continue
      if (drawn) return picture
      if (!color) return null
      layers.push({ color, fades: faded })
      if (color[3] === 1 && faded.length === 0) break
    }
    const seen = blend(layers, 0)
    if (seen[3] === 1) return seen
    const back = ground()
    if (!back && picturedGround()) return picture
    return back && over(seen, back)
  }
  const hex = color => "#" + color.slice(0, 3)
    .map(part => Math.round(part).toString(16).padStart(2, "0")).join("")
  const top = () => {
    const looked = [0.5, 0.3, 0.7, 0.1, 0.9].map(share => at(innerWidth * share))
    const seen = looked.filter(each => each && each !== picture).map(hex)
    pictured = shown && !document.hidden && looked.filter(each => each === picture).length > seen.length
    const count = color => seen.filter(each => each === color).length
    const most = seen.reduce((best, each) => count(each) > count(best) ? each : best, seen[0])
    if (most) return most
    const said = declaredTheme() || ground()
    return said ? hex(said) : null
  }
  let color = null
  try { color = top() } catch { color = null }
  const title = typeof document.title === "string" ? document.title.trim().slice(0, 300) : ""
  return [location.href, typeof png === "string" && png.length <= 12288 ? png : null, settled === true, title, color, pictured]
})()
