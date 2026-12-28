(function () {
  const credentials = navigator.credentials
  if (!credentials) return
  const message = __NESSA_PASSKEY_MESSAGE__
  for (const name of ["get", "create"]) {
    const original = credentials[name]
    if (typeof original !== "function") continue
    credentials[name] = function (options) {
      if (!options || !options.publicKey) return original.apply(this, arguments)
      if (options.mediation !== "conditional") {
        try {
          window.ipc.postMessage("passkey")
        } catch {}
      }
      return Promise.reject(new DOMException(message, "NotAllowedError"))
    }
  }
  const kind = window.PublicKeyCredential
  if (!kind) return
  for (const name of [
    "isConditionalMediationAvailable",
    "isUserVerifyingPlatformAuthenticatorAvailable",
  ]) {
    if (typeof kind[name] === "function") kind[name] = () => Promise.resolve(false)
  }
})()
