import { useEffect, useRef, useState } from "react"
import { Slider } from "@nessa-ui/react/slider"
import { readCardTextSize, setCardTextSize } from "../../../host"
import { TEXT_SIZES, textSizeAt, textStepOf } from "../../../sketch"
import { setting } from "../model/settings-catalogue"
import { Group, Row } from "./settings-controls"

export function CardTextSize() {
  const [step, setStep] = useState<number | null>(null)
  const saving = useRef<Promise<void>>(Promise.resolve())
  const saved = useRef(0)
  useEffect(() => {
    let shown = true
    readCardTextSize().then(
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
    setStep(next)
    saving.current = saving.current
      .then(() => setCardTextSize(textSizeAt(next).size))
      .then(() => void (saved.current = next))
      .catch((error: unknown) => {
        console.warn("Settings: the size of text on cards was not saved", error)
        setStep((now) => (now === next ? saved.current : now))
      })
  }
  const { name } = textSizeAt(step)
  return (
    <Group>
      <Row id="card-text-size">
        <span className="flex items-center gap-3">
          <span className="text-muted-foreground nessa-text-3">{name}</span>
          <Slider
            aria-label={setting("card-text-size").label}
            className="w-40"
            value={step}
            valueText={name}
            max={TEXT_SIZES.length - 1}
            onValueChange={choose}
          />
        </span>
      </Row>
    </Group>
  )
}
