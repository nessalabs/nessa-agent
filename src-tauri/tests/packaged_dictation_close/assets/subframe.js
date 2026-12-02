if (location.href === "tauri://localhost/desktop.html" && window !== window.top) {
  const handler = window.webkit.messageHandlers.nessaPackagedCloseFixture
  const marker = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("")
  handler.postMessage(`child|${marker}|`).then(
    () => handler.postMessage(`fault|${marker}|`),
    () => handler.postMessage(`child-refused|${marker}|`),
  )
}
