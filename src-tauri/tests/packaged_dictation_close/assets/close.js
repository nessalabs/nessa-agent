;(() => {
  if (location.href !== "__FIXTURE_URL__" || window !== window.top) {
    throw new Error("wrong fixture document")
  }
  const handler = window.webkit.messageHandlers["__FIXTURE_HANDLER__"]
  const marker = Array.from(crypto.getRandomValues(new Uint8Array(__MARKER_BYTES__)), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("")
  const post = (kind, flight = "", claimedMarker = marker) =>
    handler.postMessage(`${kind}|${claimedMarker}|${flight}`)

  Object.defineProperty(window, "__MARKER_PROPERTY__", { value: () => marker })
  let waiting = false
  Object.defineProperty(window, "__WAITING_PROPERTY__", {
    value: () => (waiting ? marker : ""),
  })
  let readySettlement = "pending"
  Object.defineProperty(window, "__READY_STATE_PROPERTY__", {
    value: () => readySettlement,
  })

  const ready = post("ready").then(
    (value) => {
      if (value !== "bound") throw new Error("unexpected Ready reply")
      readySettlement = value
      return value
    },
    (error) => {
      readySettlement = `rejected:${String(error?.message ?? error)}`
      return "retire"
    },
  )
  Object.defineProperty(window, "__READY_WITNESS_PROPERTY__", {
    value: () => ready.then(() => readySettlement),
  })
  ready
    .then(async (ready) => {
      if (ready === "retire") return
      if (document.readyState === "loading") {
        await new Promise((resolve) =>
          document.addEventListener("DOMContentLoaded", resolve, { once: true }),
        )
      }
      const child = document.createElement("iframe")
      child.src = location.href
      document.body.append(child)
      while (true) {
        waiting = true
        const flight = await post("listen")
        waiting = false
        if (flight === "retire") return
        if (flight.startsWith("hold:")) {
          const original = flight.slice(5)
          await post("prepared", original)
          const replacement = await post("park-ack", original)
          if (replacement === "retire") return
          const [currentFlight, currentMarker] = replacement.split(",")
          const rejected = () => {}
          const unexpectedlyAccepted = () => post("fault")
          await post("ack", original).then(unexpectedlyAccepted, rejected)
          await post("ack", currentFlight, currentMarker).then(
            unexpectedlyAccepted,
            rejected,
          )
          return
        }
        try {
          await post("prepared", flight).catch(() => {})
          await post("ack", flight)
        } catch {}
      }
    })
    .catch(() => post("fault"))
  return "injected"
})()
