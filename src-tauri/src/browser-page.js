(() => {
  const channel = __NESSA_CHANNEL__
  const longest = __NESSA_LONGEST__
  const written = JSON.stringify
  const post = (message) => {
    try {
      if (!window.ipc || typeof window.ipc.postMessage !== "function") return false
      const body = written({ ...message, channel, toJSON: undefined })
      if (body.length > longest) return false
      window.ipc.postMessage(body)
      return true
    } catch {
      return false
    }
  }
  const waits = new Map()
  let next = 1
  const denied = () => new DOMException("Not allowed", "NotAllowedError")
  window[Symbol.for("nessa.browser.settle")] = (request, allow) => {
    const wait = waits.get(String(request))
    if (!wait) return
    waits.delete(String(request))
    if (allow) wait.allow()
    else wait.deny()
  }
  const ask = (prompt, allow, deny) => {
    const request = String(next++)
    waits.set(request, { allow, deny })
    post({ kind: "permission", request, prompt })
  }
  const media = navigator.mediaDevices
  if (media && typeof media.getUserMedia === "function") {
    const original = media.getUserMedia.bind(media)
    media.getUserMedia = (constraints) =>
      new Promise((resolve, reject) => {
        const video = !!(constraints && constraints.video)
        const audio = !!(constraints && constraints.audio)
        const run = () => original(constraints).then(resolve, reject)
        if (video && audio)
          ask(
            "camera",
            () => ask("microphone", run, () => reject(denied())),
            () => reject(denied()),
          )
        else if (video) ask("camera", run, () => reject(denied()))
        else if (audio) ask("microphone", run, () => reject(denied()))
        else reject(denied())
      })
  }
  const geo = navigator.geolocation
  if (geo && typeof geo.getCurrentPosition === "function") {
    const original = geo.getCurrentPosition.bind(geo)
    geo.getCurrentPosition = (success, error, options) => {
      ask(
        "location",
        () => original(success, error, options),
        () => {
          if (typeof error === "function") error({ code: 1, message: "Not allowed" })
        },
      )
    }
  }
  if (typeof Notification === "function" && typeof Notification.requestPermission === "function") {
    const original = Notification.requestPermission.bind(Notification)
    Notification.requestPermission = (...args) =>
      new Promise((resolve) => {
        ask(
          "notifications",
          () => {
            Promise.resolve(original(...args)).then(resolve, () => resolve("denied"))
          },
          () => resolve("denied"),
        )
      })
  }
  const clipboard = navigator.clipboard
  if (clipboard && typeof clipboard.readText === "function") {
    const original = clipboard.readText.bind(clipboard)
    clipboard.readText = () =>
      new Promise((resolve, reject) => {
        ask(
          "clipboard",
          () => original().then(resolve, reject),
          () => reject(denied()),
        )
      })
  }
  const openInTab = (event) => {
    if (!event.isTrusted || event.defaultPrevented) return
    const background = event.type === "auxclick" ? event.button === 1 : event.metaKey || event.ctrlKey
    if (!background) return
    const node = event.target instanceof Element ? event.target : null
    const link = node && node.closest ? node.closest("a[href]") : null
    if (!link || typeof link.href !== "string") return
    event.preventDefault()
    event.stopPropagation()
    post({ kind: "openTab", href: link.href })
  }
  document.addEventListener("click", openInTab, true)
  document.addEventListener("auxclick", openInTab, true)
  const siteOf = (host) => {
    const name = host.replace(/\.$/, "").toLowerCase()
    if (/^[\d.]+$/.test(name) || name.includes(":")) return name
    const labels = name.split(".")
    const shared = ["ac", "co", "com", "edu", "gov", "go", "ne", "net", "or", "org"]
    const country = labels.at(-1)?.length === 2 && shared.includes(labels.at(-2) ?? "")
    return labels.slice(country ? -3 : -2).join(".")
  }
  const openInPreview = (event) => {
    if (!event.isTrusted || event.defaultPrevented || event.button !== 0) return
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    if (window.top !== window) return
    const link = event
      .composedPath()
      .find((each) => each instanceof Element && each.matches("a[href]"))
    if (!link || typeof link.href !== "string" || link.hasAttribute("download")) return
    if (link.protocol !== "http:" && link.protocol !== "https:") return
    if (siteOf(link.hostname) === siteOf(location.hostname)) return
    if (post({ kind: "openPreview", href: link.href })) event.preventDefault()
  }
  window.addEventListener("click", openInPreview)
  window.addEventListener(
    "pointerdown",
    (event) => {
      if (event.isTrusted) post({ kind: "pressed" })
    },
    true,
  )
  const every = window.setInterval.bind(window)
  const stop = window.clearInterval.bind(window)
  let watching = 0
  let held = false
  const innermost = () => {
    let at = document.activeElement
    while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement
    return at
  }
  const watchFrame = () => {
    if (innermost()?.tagName !== "IFRAME") {
      stop(watching)
      watching = 0
      return
    }
    const holds = document.hasFocus()
    if (holds && !held) post({ kind: "pressed" })
    held = holds
  }
  window.addEventListener("blur", (event) => {
    if (!event.isTrusted || event.target !== window || watching) return
    held = false
    watching = every(watchFrame, 100)
  })
  window.addEventListener("keydown", (event) => {
    if (!event.isTrusted || event.defaultPrevented || event.repeat) return
    if (event.isComposing || event.keyCode === 229) return
    const { code, metaKey, ctrlKey, shiftKey, altKey } = event
    const modified = metaKey || ctrlKey
    if (code !== "Escape" && !(code === "Enter" && modified)) return
    if (code === "Escape" && document.fullscreenElement) return
    post({ kind: "key", code, metaKey, ctrlKey, shiftKey, altKey })
  })
  document.addEventListener(
    "contextmenu",
    (event) => {
      const node = event.target instanceof Element ? event.target : null
      const link = node && node.closest ? node.closest("a[href]") : null
      const image = node && node.closest ? node.closest("img[src]") : null
      event.preventDefault()
      post({
        kind: "context",
        href: link && typeof link.href === "string" ? link.href : "",
        image: image ? image.currentSrc || image.src || "" : "",
      })
    },
    true,
  )
})()
