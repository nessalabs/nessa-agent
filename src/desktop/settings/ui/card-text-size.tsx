import { useEffect, useRef, useState } from "react"
import { readCardTextSize, setCardTextSize } from "../../../host"
import { TEXT_SIZES, textSizeAt, textStepOf } from "../../../sketch"
import { setting } from "../model/settings-catalogue"
import { Row } from "./settings-controls"

const saves = { last: Promise.resolve() }

export function CardTextSize() {
  const [step, setStep] = useState<number | null>(null)
  const latest = useRef<object>({})
  const saved = useRef(0)
  useEffect(() => {
    let shown = true
    saves.last.then(readCardTextSize).then(
      (size) => {
        if (!shown || size === null) return
        saved.current = textStepOf(size)
        setStep(saved.current)
      },
      (error: unknown) =>
        console.warn("Settings: the size of text on cards was not read", error),
    )
    return () => {
      shown = false
    }
  }, [])
  if (step === null) return null
  const choose = (next: number) => {
    const mine = {}
    latest.current = mine
    setStep(next)
    saves.last = saves.last
      .then(() => setCardTextSize(textSizeAt(next).size))
      .then(() => void (saved.current = next))
      .catch((error: unknown) => {
        console.warn("Settings: the size of text on cards was not saved", error)
        if (latest.current === mine) setStep(saved.current)
      })
  }
  const { name } = textSizeAt(step)
  return (
    <Row id="card-text-size">
      <span className="flex items-center gap-3">
        <span className="text-muted-foreground nessa-text-3">{name}</span>
        <input
          type="range"
          aria-label={setting("card-text-size").label}
          aria-valuetext={name}
          className="desktop-slider"
          min={0}
          max={TEXT_SIZES.length - 1}
          value={step}
          onChange={(event) => choose(Number(event.target.value))}
        />
      </span>
    </Row>
  )
}
