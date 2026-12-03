// Runs inside the visited page. Canvas reads follow that page's origin and
// CORS rules. Only a small raster image, the title and one flag ever cross
// back into toolbar chrome.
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
  const media = [...document.querySelectorAll("video,audio")].some(each =>
    !each.paused && !each.ended && !each.muted && each.volume > 0 && each.readyState > 2)
  const contexts = window[Symbol.for("nessa.browser.audio")]
  const synth = contexts instanceof Set &&
    [...contexts].some(each => each.deref?.()?.state === "running")
  const title = typeof document.title === "string" ? document.title.trim().slice(0, 300) : ""
  return [location.href, typeof png === "string" && png.length <= 12288 ? png : null, settled === true, title, media || synth]
})()
