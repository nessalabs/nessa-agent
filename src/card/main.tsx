import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import "@fontsource-variable/geist"
import "../styles.css"

import {
  cardNow,
  cardSized,
  clickOnCard,
  closeCard,
  copyFromCard,
  onCard,
  onCardMouse,
  pickOnCard,
  guessOnCard,
  readAskKeys,
  setCardTextSize,
  replyOnCard,
  stepOnCard,
  takeKeysOnCard,
} from "../host"
import { cardPage } from "./application/card-page"
import { ScreenCard } from "./ui/screen-card"

document.documentElement.classList.add("dark")

const page = cardPage({
  now: cardNow,
  sized: cardSized,
  close: closeCard,
  pick: pickOnCard,
  copy: copyFromCard,
  step: stepOnCard,
  guess: guessOnCard,
  click: clickOnCard,
  takeKeys: takeKeysOnCard,
  reply: replyOnCard,
  holdKeys: readAskKeys,
  resizeText: setCardTextSize,
})

const container = document.getElementById("root")
if (!container) throw new Error("missing #root")

void Promise.all([onCard(page.draw), onCardMouse(page.mouse)])
  .catch((error: unknown) => console.warn("The card does not hear its host", error))
  .then(() =>
    createRoot(container).render(
      <StrictMode>
        <ScreenCard page={page} />
      </StrictMode>,
    ),
  )
