(() => {
  const channel = __NESSA_CHANNEL__
  const settling = __NESSA_SETTLING__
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
  const waits = { __proto__: null }
  let asked = 0
  const denied = () => new DOMException("Not allowed", "NotAllowedError")
  const settle = (key, request, allow) => {
    if (key !== settling) return
    const wait = waits[request]
    if (!wait) return
    delete waits[request]
    if (allow) wait.allow()
    else wait.deny()
  }
  Object.defineProperty(window, "nessaBrowserSettle", { value: settle })
  const ask = (prompt, allow, deny) => {
    const request = `${++asked}`
    waits[request] = { allow, deny }
    post({ kind: "permission", request, prompt })
  }
  const replace = (target, name, make) => {
    let owner = target
    while (owner && !Object.hasOwn(owner, name)) owner = Object.getPrototypeOf(owner)
    const native = owner?.[name]
    if (typeof native !== "function") return
    const before = Object.getOwnPropertyDescriptor(owner, name)
    Object.defineProperty(owner, name, { ...before, value: make(native.bind(target)) })
  }
  replace(navigator.mediaDevices, "getUserMedia", (native) => (constraints) => {
    const { video, audio } = constraints ?? {}
    return new Promise((resolve, reject) => {
      const refuse = () => reject(denied())
      const run = () =>
        native({ ...constraints, video: video || false, audio: audio || false }).then(
          resolve,
          reject,
        )
      if (video && audio) ask("camera", () => ask("microphone", run, refuse), refuse)
      else if (video) ask("camera", run, refuse)
      else if (audio) ask("microphone", run, refuse)
      else refuse()
    })
  })
  const unplaced = (error) => () => {
    if (typeof error === "function") error({ code: 1, message: "Not allowed" })
  }
  const watches = { __proto__: null }
  let watched = 0
  replace(navigator.geolocation, "getCurrentPosition", (native) => (success, error, options) => {
    ask("location", () => native(success, error, options), unplaced(error))
  })
  replace(navigator.geolocation, "watchPosition", (native) => (success, error, options) => {
    const id = ++watched
    const watch = { native: 0 }
    watches[id] = watch
    const run = () => {
      if (watches[id] === watch) watch.native = native(success, error, options)
    }
    ask("location", run, unplaced(error))
    return id
  })
  replace(navigator.geolocation, "clearWatch", (native) => (id) => {
    const watch = watches[id]
    if (!watch) return
    delete watches[id]
    if (watch.native) native(watch.native)
  })
  if (typeof Notification === "function")
    replace(
      Notification,
      "requestPermission",
      (native) =>
        (...args) =>
          new Promise((resolve) => {
            const refuse = () => resolve("denied")
            ask("notifications", () => Promise.resolve(native(...args)).then(resolve, refuse), refuse)
          }),
    )
  for (const name of ["read", "readText"])
    replace(
      navigator.clipboard,
      name,
      (native) =>
        (...args) =>
          new Promise((resolve, reject) => {
            ask(
              "clipboard",
              () => native(...args).then(resolve, reject),
              () => reject(denied()),
            )
          }),
    )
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
  const frame = window.requestAnimationFrame.bind(window)
  const later =
    typeof window.setTimeout === "function" ? window.setTimeout.bind(window) : null
  const cancelLater =
    typeof window.clearTimeout === "function" ? window.clearTimeout.bind(window) : null
  const styleOf = window.getComputedStyle.bind(window)
  const stillFrames = 10
  const repaintRest = 100
  const repaintBurst = 60
  const repaintRefill = 50
  const mutationRest = 200
  let pictures = new Set()
  const topNow = () => {
    pictures = new Set()
    const fades = new Map()
    const fadeOf = (element) => {
      if (!element) return 1
      if (!fades.has(element)) {
        const around = element.parentElement ?? element.getRootNode().host
        fades.set(element, styleOf(element).opacity * fadeOf(around))
      }
      return fades.get(element)
    }
    const parts = []
    const coveredBy = (element) => {
      const fade = fadeOf(element)
      const { backgroundColor, backgroundImage, backgroundPosition, backgroundSize } =
        styleOf(element)
      const source = element.currentSrc ?? element.src
      const drawn = backgroundImage !== "none" || Boolean(source)
      if (fade === 0 || (!drawn && backgroundColor === "rgba(0, 0, 0, 0)")) return false
      parts.push(backgroundColor, fade)
      if (drawn) {
        pictures.add(element)
        const { left, top } = element.getBoundingClientRect()
        parts.push(backgroundPosition, backgroundSize)
        parts.push(backgroundImage, source, Math.round(left), Math.round(top))
      }
      return fade === 1 && backgroundColor.startsWith("rgb(")
    }
    const coveredIn = (root, x) =>
      root
        .elementsFromPoint(x, 1)
        .some(
          (element) =>
            root.contains(element) &&
            ((element.shadowRoot && coveredIn(element.shadowRoot, x)) || coveredBy(element)),
        )
    try {
      for (const share of [0.5, 0.3, 0.7, 0.1, 0.9]) {
        parts.push("at")
        if (!coveredIn(document, innerWidth * share) && document.body) coveredBy(document.body)
      }
    } catch {
      return ""
    }
    return parts.join()
  }
  const isMoving = (where) => {
    try {
      return document
        .getAnimations()
        .some(({ playState, effect }) => playState === "running" && effect?.target && where(effect.target))
    } catch {
      return false
    }
  }
  const overTop = (element) => {
    const { top, bottom } = element.getBoundingClientRect()
    return top <= 1 && bottom >= 0
  }
  let top = ""
  let looking = false
  let still = 0
  let owed = false
  let unsettled = false
  let toldAt = -repaintRest
  let lookedAt = 0
  let credit = repaintBurst
  let fromMutation = false
  let mutationCooling = false
  let mutationPending = false
  let mutationTimer = 0
  const clearMutationCooldown = () => {
    if (mutationTimer && cancelLater) cancelLater(mutationTimer)
    mutationTimer = 0
    mutationCooling = false
    mutationPending = false
  }
  const watchFromMutation = () => {
    if (looking) {
      mutationPending = true
      return
    }
    still = 0
    fromMutation = true
    looking = true
    frame(look)
  }
  const coolMutation = () => {
    if (!later || mutationCooling) return
    mutationCooling = true
    mutationTimer = later(() => {
      mutationTimer = 0
      mutationCooling = false
      if (mutationPending) {
        mutationPending = false
        watchFromMutation()
      }
    }, mutationRest)
  }
  const look = (at) => {
    const now = topNow()
    const changed = now !== top
    if (pictures.size > 0 && isMoving((element) => pictures.has(element))) owed = true
    still = changed ? 0 : still + 1
    credit = Math.min(repaintBurst, credit + (at - lookedAt) / repaintRefill)
    lookedAt = at
    if (credit >= 1 && (changed || (owed && at - toldAt >= repaintRest))) {
      top = now
      owed = false
      still = 0
      unsettled = true
      fromMutation = false
      toldAt = at
      credit -= 1
      post({ kind: "repainted" })
    }
    if (!changed && !unsettled && !owed && fromMutation) {
      fromMutation = false
      looking = isMoving(overTop)
      if (looking) {
        frame(look)
        return
      }
      coolMutation()
      return
    }
    if (still < stillFrames || owed) {
      frame(look)
      return
    }
    if (unsettled) post({ kind: "repainted" })
    unsettled = false
    fromMutation = false
    looking = isMoving(overTop)
    if (looking) {
      frame(look)
      return
    }
    if (mutationPending) coolMutation()
  }
  const watchTop = () => {
    clearMutationCooldown()
    fromMutation = false
    still = 0
    if (looking) return
    looking = true
    frame(look)
  }
  const onMutation = () => {
    if (mutationCooling || looking) {
      mutationPending = true
      return
    }
    watchFromMutation()
  }
  const atTop = (node) =>
    node === document ||
    node === document.body ||
    node === document.documentElement ||
    (node instanceof Element && node.getBoundingClientRect().top <= 1)
  const onRepaint = (event) => {
    if (!event.isTrusted || owed) return
    if (event.target !== window && !atTop(event.target)) return
    owed = true
    watchTop()
  }
  if (window.top === window) {
    const early = { capture: true, passive: true }
    for (const kind of ["scroll", "load", "transitionend", "animationend"])
      window.addEventListener(kind, onRepaint, early)
    window.addEventListener("DOMContentLoaded", onRepaint)
    window.addEventListener("pageshow", onRepaint)
    for (const kind of ["transitionrun", "animationstart"])
      window.addEventListener(kind, watchTop, early)
    new MutationObserver(onMutation).observe(document, {
      attributes: true,
      childList: true,
      subtree: true,
    })
    new PerformanceObserver(() => {
      post({ kind: "painted" })
      owed = true
      watchTop()
    }).observe({ type: "paint", buffered: true })
  }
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
