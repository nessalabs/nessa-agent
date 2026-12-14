(() => {
  const channel = __NESSA_CHANNEL__
  const post = (message) => {
    try {
      if (window.ipc && typeof window.ipc.postMessage === "function")
        window.ipc.postMessage(JSON.stringify({ ...message, channel }))
    } catch {
      return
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
