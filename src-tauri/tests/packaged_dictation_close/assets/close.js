if (location.href === "tauri://localhost/desktop.html") {
  const handler = window.webkit.messageHandlers.nessaPackagedCloseFixture
  const marker = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("")
  const post = (kind, flight = "") => handler.postMessage(`${kind}|${marker}|${flight}`)

  if (window === window.top) {
    Object.defineProperty(window, "fixtureMarker", { value: () => marker })
    let waiting = false
    Object.defineProperty(window, "fixtureWaiting", {
      value: () => (waiting ? marker : ""),
    })

    post("ready")
      .then(async () => {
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
            for (const attempted of [original, replacement]) {
              await post("ack", attempted).then(
                () => post("fault"),
                () => {},
              )
            }
            return
          }
          try {
            await post("prepared", flight).catch(() => {})
            await post("ack", flight)
          } catch {}
        }
      })
      .catch(() => post("fault"))
  } else {
    post("child").then(
      () => post("fault"),
      () => post("child-refused"),
    )
  }
}
