import { DesktopIcon } from "../../ui/icons"
import type { Trouble } from "../model/phone-session"
import type { Phone, PhoneInstall, PhonePower } from "../model/phones"
import { FoldBody } from "./fold-body"
import { PhoneBody } from "./phone-body"

function wordsOf(power: PhonePower, isGettingReady: boolean): string {
  if (power === "stopping") return "Turning off"
  if (isGettingReady) return "Getting it ready"
  return "Starting"
}

export function WaitingPhone({
  phone,
  power,
  install,
  isAlreadyOn = false,
  isSlow,
  trouble,
  onStart,
}: {
  phone: Phone | undefined
  power: Exclude<PhonePower, "on">
  install?: PhoneInstall
  isAlreadyOn?: boolean
  isSlow: boolean
  trouble?: Trouble
  onStart: () => void
}) {
  const name = phone?.name ?? "iPhone"
  const inside = (
    <>
      {power === "off" ? (
        <>
          <button
            type="button"
            className="phone-start"
            aria-label={`Start ${name}`}
            data-phone-focus=""
            onClick={onStart}
          >
            <span className="phone-start-mark" aria-hidden="true">
              <DesktopIcon name="resume" />
            </span>
            Start
          </button>
          {trouble?.reason ? <p className="phone-reason">{trouble.reason}</p> : null}
        </>
      ) : (
        <div className="phone-starting" role="status" tabIndex={-1} data-phone-focus="">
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
          <span>{wordsOf(power, isAlreadyOn || install !== undefined)}</span>
          {isSlow && !isAlreadyOn && power === "starting" ? (
            <span className="phone-slow">The first start can take a few minutes</span>
          ) : null}
        </div>
      )}
    </>
  )
  return phone?.model?.folds ? (
    <div className="phone-stage">
      <FoldBody model={phone.model} degrees={0} roll={0} side="outside">
        {inside}
      </FoldBody>
    </div>
  ) : (
    <PhoneBody phone={phone}>{inside}</PhoneBody>
  )
}
