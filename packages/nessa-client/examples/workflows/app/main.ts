import type { NessaPage } from "@nessa/client"

import "./styles.css"
import { openDesk } from "./desk"
import { showPage } from "./screen/page"

const { nessa } = window as Window & { readonly nessa?: NessaPage }
const main = document.querySelector("main")

if (main && nessa) {
  const desk = openDesk({
    nessa,
    clock: {
      after: (ms, run) => {
        const timer = setTimeout(run, ms)
        return () => clearTimeout(timer)
      },
    },
    newId: () => crypto.randomUUID(),
  })
  showPage({ main, desk, nessa })
  void desk.load()
  const keep = () => void desk.save()
  window.addEventListener("pagehide", keep)
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") keep()
  })
} else if (main) main.textContent = "Open Workflows in Nessa to use it."
