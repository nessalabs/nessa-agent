/**
 * The page a hosted organization gateway's identity provider sends a
 * browser window back to: it hands its own address (the code and state,
 * never a token) to the window that is waiting on this origin, and says
 * the person can close it.
 */
import { HOSTED_RETURN_CHANNEL } from "./hosted-return"

new BroadcastChannel(HOSTED_RETURN_CHANNEL).postMessage(window.location.href)
document.body.textContent =
  "You are signed in. You can close this tab and go back to Nessa."
