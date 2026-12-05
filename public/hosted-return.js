new BroadcastChannel("nessa-hosted-sign-in").postMessage(window.location.href)
document.body.textContent =
  "You are signed in. You can close this tab and go back to Nessa."
