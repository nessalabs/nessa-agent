import type { NessaPage } from "@nessa/client"

import { monotonicWallClock } from "../../../../../src/conversation/adapters/browser/wall-clock"
import "./styles.css"
import { openDesk } from "./desk"
import { showPage } from "./page"

const WAITS_FOR_THE_PERSON_MS = 3000

const { nessa } = window as Window & { readonly nessa?: NessaPage }
const main = document.querySelector("main")

if (main && nessa) {
  const desk = openDesk(nessa)
  let clock = monotonicWallClock()
  showPage({ main, desk, nessa, clock: () => clock() })
  void desk.load()
  const lookAgain = () =>
    setTimeout(
      () =>
        requestAnimationFrame(() => {
          if (desk.waitsForThePerson()) void desk.load().finally(lookAgain)
          else lookAgain()
        }),
      WAITS_FOR_THE_PERSON_MS,
    )
  lookAgain()
  const look = () => {
    if (document.visibilityState !== "visible") return
    clock = monotonicWallClock()
    void desk.load()
  }
  window.addEventListener("focus", look)
  document.addEventListener("visibilitychange", look)
} else if (main) main.textContent = "Open iMessage in Nessa to use it."
