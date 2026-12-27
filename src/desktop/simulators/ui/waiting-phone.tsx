import { DesktopIcon } from "../../ui/icons"
import type { Phone, PhoneInstall, PhonePower } from "../model/phones"
import { PhoneBody } from "./phone-body"

function wordsOf(power: PhonePower, install: PhoneInstall | undefined): string {
  if (power === "stopping") return "Turning off"
  if (install) return "Getting it ready"
  return "Starting"
}

export function WaitingPhone({
  phone,
  power,
  install,
  isSlow,
  onStart,
}: {
  phone: Phone | undefined
  power: Exclude<PhonePower, "on">
  install?: PhoneInstall
  isSlow: boolean
  onStart: () => void
}) {
  const name = phone?.name ?? "iPhone"
  return (
    <PhoneBody phone={phone}>
      {power === "off" ? (
        <button
          type="button"
          className="phone-start"
          aria-label={`Start ${name}`}
          onClick={onStart}
        >
          <span className="phone-start-mark" aria-hidden="true">
            <DesktopIcon name="resume" />
          </span>
          Start
        </button>
      ) : (
        <div className="phone-starting" role="status">
          <span
            className="phone-bar"
            data-moving={install?.percent === undefined || undefined}
            aria-hidden="true"
          >
            <span
              style={
                install?.percent === undefined
                  ? undefined
                  : { transform: `scaleX(${install.percent / 100})` }
              }
            />
          </span>
          <span>{wordsOf(power, install)}</span>
          {isSlow && power === "starting" ? (
            <span className="phone-slow">The first start can take a few minutes</span>
          ) : null}
        </div>
      )}
    </PhoneBody>
  )
}
