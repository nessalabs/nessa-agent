import type { NessaPage } from "@nessa/client"

import { monotonicWallClock } from "../../../../../src/conversation/adapters/browser/wall-clock"
import "./styles.css"
import { openDesk } from "./desk"
import { showPage } from "./page"

const { nessa } = window as Window & { readonly nessa?: NessaPage }
const main = document.querySelector("main")

if (main && nessa) {
  const desk = openDesk(nessa)
  let clock = monotonicWallClock()
  showPage({ main, desk, nessa, clock: () => clock() })
  void desk.load()
  const look = () => {
    if (document.visibilityState !== "visible") return
    clock = monotonicWallClock()
    void desk.load()
  }
  window.addEventListener("focus", look)
  document.addEventListener("visibilitychange", look)
} else if (main) main.textContent = "Open iMessage in Nessa to use it."
