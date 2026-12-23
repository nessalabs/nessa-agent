import { openNessaPage } from "../composition/page.js"
import { pageTokensCss, pageTokensStyleId } from "../protocol/page-messages.js"

const host = window.parent

Object.assign(window, {
  nessa: openNessaPage({
    port: {
      post: (message) => host.postMessage(message, "*"),
      listen: (handler) =>
        window.addEventListener("message", (event) => {
          if (event.source === host) handler(event.data)
        }),
    },
    theme:
      getComputedStyle(document.documentElement).colorScheme === "dark"
        ? "dark"
        : "light",
    wear: (context) => {
      const style = document.getElementById(pageTokensStyleId)
      if (style) style.textContent = pageTokensCss(context)
    },
    random: (bytes) => crypto.getRandomValues(bytes),
  }),
})
