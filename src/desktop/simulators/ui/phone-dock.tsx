import type { ReactNode } from "react"
import { DesktopIcon } from "../../ui/icons"
import { IconButton } from "../../ui/icon-button"
import { flat, isPosed, percentOpen, poses } from "../model/fold"
import { nextOrientation, type Orientation } from "../model/held"
import type { PhoneInput } from "../model/phone-inputs"
import type { Filming } from "./use-film"
import type { Pointing } from "./use-pointing"
import type { Folding } from "./use-fold"

const button = { size: "lg", tooltipSide: "below" } as const

export function PhoneDock({
  orientation,
  folding,
  isShown,
  look,
  onInput,
  onPhoto,
  filming,
  pointing,
}: {
  orientation: Orientation
  folding: Folding | undefined
  isShown: boolean
  look: ReactNode
  onInput: (input: PhoneInput) => void
  onPhoto: (() => void) | undefined
  filming: Filming | undefined
  pointing: Pointing | undefined
}) {
  const percent = folding ? percentOpen(folding.degrees) : 0
  return (
    <div className="phone-controls" data-folds={folding !== undefined || undefined}>
      <div className="phone-dock" role="toolbar" aria-label="Phone buttons">
        <IconButton
          {...button}
          icon="home"
          label="Home"
          onClick={() => onInput({ kind: "press", button: "home" })}
        />
        <IconButton
          {...button}
          icon="privateChannel"
          label="Lock or wake"
          onClick={() => onInput({ kind: "press", button: "side" })}
        />
        <IconButton
          {...button}
          icon="rotatePhone"
          label="Rotate"
          onClick={() => onInput({ kind: "turn", to: nextOrientation(orientation) })}
        />
        {onPhoto ? (
          <IconButton
            {...button}
            icon="screenshot"
            label="Add a screenshot to the message"
            disabled={!isShown}
            onClick={onPhoto}
          />
        ) : null}
        {filming ? (
          <IconButton
            {...button}
            className={filming.ms === undefined ? undefined : "phone-stop-recording"}
            icon={filming.ms === undefined ? "record" : "stop"}
            label={
              filming.ms === undefined
                ? "Record a video for the message"
                : "Stop recording"
            }
            disabled={filming.ms === undefined && !isShown}
            onClick={filming.toggle}
          />
        ) : null}
        {pointing ? (
          <IconButton
            {...button}
            icon="pickElement"
            label="Point at something for the message"
            aria-pressed={pointing.isOn}
            disabled={!pointing.isOn && !isShown}
            onClick={pointing.toggle}
          />
        ) : null}
        {look}
        {folding ? (
          <div className="phone-fold-controls" role="group" aria-label="Fold">
            <span className="phone-dock-line" aria-hidden="true" />
            {poses.map(({ id, label, degrees, icon }) => (
              <IconButton
                {...button}
                key={id}
                icon={<DesktopIcon name={icon} />}
                label={label}
                aria-pressed={isPosed(folding.goal, degrees)}
                onClick={() => folding.go(degrees)}
              />
            ))}
            <input
              type="range"
              className="desktop-slider phone-fold-slider"
              aria-label="How far it is open"
              aria-valuetext={`${percentOpen(folding.aim)}%`}
              min={0}
              max={flat}
              step={1}
              value={Math.round(folding.aim)}
              onPointerDown={folding.hold}
              onChange={(event) => folding.drag(Number(event.target.value))}
            />
            <output className="phone-fold-percent">{percent}%</output>
          </div>
        ) : null}
      </div>
    </div>
  )
}
