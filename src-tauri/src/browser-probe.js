// Runs inside the visited page. Canvas reads follow that page's origin and
// CORS rules. Only a small raster image, the title and the colour at the
// page's top edge ever cross back into toolbar chrome.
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
  const over = (front, back) =>
    [0, 1, 2].map(at => front[at] * front[3] + back[at] * (1 - front[3])).concat(1)
  const solid = element => {
    const style = element && getComputedStyle(element)
    const color = style && style.backgroundImage === "none" ? read(style.backgroundColor) : null
    return color && color[3] === 1 ? color : null
  }
  const declaredTheme = () => {
    const meta = [...document.querySelectorAll('meta[name="theme-color"]')]
      .find(each => !each.media || matchMedia(each.media).matches)
    const color = meta ? read(meta.content.trim()) : null
    return color && color[3] === 1 ? color : null
  }
  const ground = () => {
    const root = getComputedStyle(document.documentElement)
    const bare = [document.documentElement, document.body].every(each => {
      const style = each && getComputedStyle(each)
      return !style || (style.backgroundImage === "none" && read(style.backgroundColor)?.[3] === 0)
    })
    const scheme = root.colorScheme === "normal"
      ? document.querySelector('meta[name="color-scheme"]')?.content ?? ""
      : root.colorScheme
    const dark = /dark/.test(scheme) &&
      (!/light/.test(scheme) || matchMedia("(prefers-color-scheme: dark)").matches)
    if (bare) return dark || document.readyState !== "complete" ? null : [255, 255, 255, 1]
    return solid(document.documentElement) || solid(document.body)
  }
  const opacity = element => {
    let shown = 1
    for (let each = element; each instanceof Element; each = each.parentElement || each.getRootNode().host)
      shown *= +getComputedStyle(each).opacity
    return shown
  }
  const stack = (root, x) => root.elementsFromPoint(x, 1).flatMap(element =>
    element.shadowRoot && root.contains(element)
      ? [...stack(element.shadowRoot, x).filter(each => element.shadowRoot.contains(each)), element]
      : root.contains(element) ? [element] : [])
  const at = x => {
    const layers = []
    for (const element of stack(document, x)) {
      if (element === document.documentElement) break
      const style = getComputedStyle(element)
      const pictured = style.backgroundImage !== "none" ||
        /^(IMG|VIDEO|CANVAS|IFRAME|OBJECT|EMBED)$/i.test(element.tagName)
      const color = read(style.backgroundColor)
      if (!pictured && color && color[3] === 0) continue
      const shown = opacity(element)
      if (shown === 0) continue
      if (pictured || !color) return null
      layers.push([color[0], color[1], color[2], color[3] * shown])
      if (color[3] * shown === 1) break
    }
    const opaque = layers.length > 0 && layers[layers.length - 1][3] === 1
    const back = opaque ? layers.pop() : ground()
    return back && layers.reduceRight((under, front) => over(front, under), back)
  }
  const hex = color => "#" + color.slice(0, 3)
    .map(part => Math.round(part).toString(16).padStart(2, "0")).join("")
  const top = () => {
    const seen = [0.5, 0.3, 0.7, 0.1, 0.9].map(share => at(innerWidth * share))
      .filter(Boolean).map(hex)
    const count = color => seen.filter(each => each === color).length
    const most = seen.reduce((best, each) => count(each) > count(best) ? each : best, seen[0])
    if (most) return most
    const said = declaredTheme() || ground()
    return said ? hex(said) : null
  }
  let color = null
  try { color = top() } catch { color = null }
  const title = typeof document.title === "string" ? document.title.trim().slice(0, 300) : ""
  return [location.href, typeof png === "string" && png.length <= 12288 ? png : null, settled === true, title, color]
})()
