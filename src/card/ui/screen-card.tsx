import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react"
import { MiniView, MiniViewAction } from "@nessa-ui/react/mini-view"
import { Check, X } from "lucide-react"

import type {
  CardFace,
  CardPage,
  CardPageShown,
  CardPlace,
  PageCard,
  Point,
  Size,
} from "../application/card-page"
import { textSizeAt, textStepOf } from "../../sketch"
import { CardChoices } from "./choices"
import { CardClick } from "./click"
import { CardDrawing } from "./drawing"
import { Marks } from "./marks"
import { CardReply } from "./reply"
import { CardTrips } from "./trips"
import "../../sketch/ui/colors.css"
import "./screen-card.css"

export function ScreenCard({ page }: { page: CardPage }) {
  const shown = useSyncExternalStore(page.subscribe, page.snapshot)
  useEffect(() => page.start(), [page])
  const { card } = shown
  return (
    <div className="screen-card-page">
      {card ? <Shown key={card.number} card={card} shown={shown} page={page} /> : null}
    </div>
  )
}

function valueUnder(at: CardPageShown["mouse"]): string | null {
  const found = at && document.elementFromPoint(at.x, at.y)
  return found?.closest<HTMLButtonElement>(".screen-card-choices button")?.value ?? null
}

const FAR = 40
const GLIDE_MS = 320
const ROOM = 96
const SIDES = 40
const STAYS = 16
const isStill = () => matchMedia("(prefers-reduced-motion: reduce)").matches

const isEmpty = (face: Extract<CardFace, { kind: "line" }>): boolean =>
  !face.text && !face.copy && !face.drawing && !face.trips && !face.choices.length

const sizeOf = ({ offsetWidth, offsetHeight }: HTMLElement) => ({
  width: offsetWidth,
  height: offsetHeight,
})

function fitText(points: number, card: HTMLElement | null, screen: Size): boolean {
  const root = document.documentElement
  const wanted = textStepOf(points)
  let step = wanted
  root.style.fontSize = `${textSizeAt(step).size}px`
  const isTooLarge = () =>
    card !== null &&
    (card.offsetHeight > screen.height - ROOM || card.offsetWidth > screen.width - SIDES)
  while (step > 0 && isTooLarge()) {
    step -= 1
    root.style.fontSize = `${textSizeAt(step).size}px`
  }
  return step < wanted
}

function TextSize({
  textSize,
  mouse,
  corner,
  isLeft,
  onPress,
}: {
  textSize: number
  mouse: CardPageShown["mouse"]
  corner: Point
  isLeft: boolean
  onPress: () => void
}) {
  const [stays, setStays] = useState<Point | null>(null)
  useEffect(() => {
    setStays((at) =>
      at && mouse && Math.hypot(mouse.x - at.x, mouse.y - at.y) <= STAYS ? at : null,
    )
  }, [mouse])
  return (
    <button
      type="button"
      aria-label={`Text size, ${textSizeAt(textStepOf(textSize)).name}`}
      className="screen-card-tool screen-card-text-size"
      data-left={isLeft || undefined}
      data-stays={stays !== null || undefined}
      style={stays ? { left: stays.x - corner.x, top: stays.y - corner.y } : {}}
      onClick={({ detail, clientX, clientY }) => {
        setStays(detail > 0 ? { x: clientX, y: clientY } : mouse)
        onPress()
      }}
    >
      Aa
    </button>
  )
}

function Shown({
  card: { number, at, marks, textSize, face },
  shown: { place, mouse, isLeaving, copied, holdKeys },
  page,
}: {
  card: PageCard
  shown: CardPageShown
  page: CardPage
}) {
  const view = useRef<HTMLElement>(null)
  const labels = useRef<(HTMLElement | null)[]>([])
  const isAtMost = useRef(false)
  const isPlaced = place !== null
  const isBare = face.kind === "line" && isEmpty(face)
  useLayoutEffect(() => {
    const element = view.current
    const measure = () => {
      isAtMost.current = fitText(
        textSize,
        element,
        isPlaced
          ? {
              width: Math.min(window.innerWidth, screen.availWidth),
              height: Math.min(window.innerHeight, screen.availHeight),
            }
          : { width: screen.availWidth, height: screen.availHeight },
      )
      page.measured(number, {
        card: element ? sizeOf(element) : { width: 0, height: 0 },
        labels: labels.current.map((label) => label && sizeOf(label)),
      })
    }
    measure()
    if (!element) return
    const sizes = new ResizeObserver(measure)
    sizes.observe(element)
    window.addEventListener("resize", measure)
    return () => {
      sizes.disconnect()
      window.removeEventListener("resize", measure)
    }
  }, [page, number, marks, at, textSize, isBare, isPlaced])

  const { corner = { x: 0, y: 0 }, isLeft = false, isAbove = false } = place ?? {}
  const stood = useRef<{ place: CardPlace; textSize: number } | null>(null)
  useLayoutEffect(() => {
    if (!place || isBare || stood.current?.place === place) return
    const from = stood.current
    stood.current = { place, textSize }
    if (from?.textSize !== textSize) return
    const { x, y } = place.corner
    const by = { x: from.place.corner.x - x, y: from.place.corner.y - y }
    if (Math.hypot(by.x, by.y) < FAR) return
    const glide = view.current?.animate(
      [{ translate: `${by.x}px ${by.y}px` }, { translate: "0 0" }],
      { duration: isStill() ? 0 : GLIDE_MS, easing: "cubic-bezier(0.77, 0, 0.175, 1)" },
    )
    return () => glide?.cancel()
  }, [place, textSize, isBare])
  return (
    <div data-in={(place !== null && !isLeaving) || undefined} className="screen-card-in">
      <Marks
        marks={marks}
        place={place}
        hasTip={at !== null}
        isWriting={face.kind === "line" && face.isWriting}
        labels={labels}
      />
      {isBare ? null : (
        <MiniView
          ref={view}
          label="Nessa"
          className="screen-card nessa-text-5"
          data-over={mouse !== null || undefined}
          style={{
            left: corner.x,
            top: corner.y,
            transformOrigin: `${isLeft ? "100%" : "0"} ${isAbove ? "100%" : "0"}`,
          }}
        >
          <Face
            face={face}
            under={valueUnder(mouse)}
            copied={copied}
            holdKeys={holdKeys}
            onPick={(label) => page.pick(number, label)}
            onCopy={() => page.copy(number)}
            onStep={(to) => page.step(number, to)}
            onClick={(isYes) => page.click(number, isYes)}
            onGuess={(at) => page.guess(number, at)}
            onTakeKeys={() => page.takeKeys(number)}
            onReply={(words) => page.reply(number, words)}
            onClose={() => page.close(number)}
          />
          <TextSize
            textSize={textSize}
            mouse={mouse}
            corner={corner}
            isLeft={isLeft}
            onPress={() => page.resizeText(isAtMost.current)}
          />
          <button
            type="button"
            aria-label="Close"
            className="screen-card-tool screen-card-close"
            data-left={isLeft || undefined}
            onClick={() =>
              face.kind === "click" ? page.click(number, false) : page.close(number)
            }
          >
            <X aria-hidden="true" />
          </button>
        </MiniView>
      )}
    </div>
  )
}

function NotSent() {
  return (
    <p role="status" className="screen-card-quiet nessa-text-4">
      That didn’t go through. Pick again.
    </p>
  )
}

function Face({
  face,
  under,
  copied,
  holdKeys,
  onPick,
  onCopy,
  onStep,
  onClick,
  onGuess,
  onTakeKeys,
  onReply,
  onClose,
}: {
  face: CardFace
  under: string | null
  copied: CardPageShown["copied"]
  holdKeys: string
  onPick: (label: string) => void
  onCopy: () => void
  onStep: (to: "next" | "back") => void
  onClick: (isYes: boolean) => void
  onGuess: (at: number) => void
  onTakeKeys: () => Promise<boolean>
  onReply: (words: string) => void
  onClose: () => void
}) {
  if (face.kind === "question") {
    const { question, choices, picked, isFailed } = face
    return (
      <>
        <p role="status">{question}</p>
        <CardChoices
          question={question}
          choices={choices}
          picked={picked}
          under={under}
          onPick={onPick}
        />
        {isFailed ? <NotSent /> : null}
      </>
    )
  }
  if (face.kind === "click") return <CardClick face={face} onClick={onClick} />
  const { text, copy, choices, picked, drawing, trips, step, guess, reply } = face
  if (drawing)
    return (
      <CardDrawing
        drawing={drawing}
        step={step}
        text={text}
        guess={guess}
        onStep={onStep}
        onGuess={onGuess}
      />
    )
  return (
    <>
      {text ? <p role="status">{text}</p> : null}
      {choices.length ? (
        <>
          <CardChoices
            question={text}
            choices={choices}
            picked={picked}
            isOpen={reply?.phase === "open"}
            under={under}
            onPick={onPick}
          />
          {reply?.isFailed ? <NotSent /> : null}
        </>
      ) : null}
      {trips ? <CardTrips trips={trips} /> : null}
      {copy === null ? null : (
        <div className="screen-card-copy">
          <p className="screen-card-quiet nessa-text-4">{copy}</p>
          <MiniViewAction size="small" onClick={onCopy}>
            {copied === "yes" ? <Check aria-hidden="true" /> : null}
            {{ no: "Copy", yes: "Copied", failed: "Try again" }[copied]}
          </MiniViewAction>
        </div>
      )}
      {reply && !choices.length ? (
        <CardReply
          reply={reply}
          holdKeys={holdKeys}
          onTakeKeys={onTakeKeys}
          onReply={onReply}
          onClose={onClose}
        />
      ) : null}
    </>
  )
}
