if (location.href === "__FIXTURE_URL__" && window !== window.top) {
  const handler = window.webkit.messageHandlers["__FIXTURE_HANDLER__"]
  const marker = Array.from(crypto.getRandomValues(new Uint8Array(__MARKER_BYTES__)), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("")
  handler.postMessage(`child|${marker}|`).then(
    () => handler.postMessage(`fault|${marker}|`),
    () => handler.postMessage(`child-refused|${marker}|`),
  )
}
