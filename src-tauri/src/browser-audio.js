// Runs in the visited page before its own scripts. It only notes the Web
// Audio contexts the page makes, so the probe can tell whether one is running.
(() => {
  const key = Symbol.for("nessa.browser.audio")
  if (window[key]) return
  const live = new Set()
  Object.defineProperty(window, key, { value: live })
  for (const name of ["AudioContext", "webkitAudioContext"]) {
    const Base = window[name]
    if (typeof Base !== "function") continue
    window[name] = new Proxy(Base, {
      construct(target, args, next) {
        const context = Reflect.construct(target, args, next)
        live.add(new WeakRef(context))
        return context
      },
    })
  }
})()
