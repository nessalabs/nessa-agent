import { DesktopIcon } from "../../ui/icons"
import { isShut } from "../model/fold"
import type { Trouble } from "../model/phone-session"
import type { Phone, PhoneInstall, PhonePower } from "../model/phones"
import { FoldBody, UponFold } from "./fold-body"
import { PhoneBody, Upright } from "./phone-body"
import type { Pose } from "./use-live-phone"
import { useFoldSpace } from "./use-fold-space"

const newPose: Pose = { degrees: 0, roll: 0 }
export const slowWords = "This can take half a minute"

function wordsOf(
  power: PhonePower,
  isGettingReady: boolean,
  isTouchLost: boolean,
): string {
  if (power === "stopping") return "Turning off"
  if (isTouchLost) return "Bringing touch back"
  if (isGettingReady) return "Getting it ready"
  return "Starting"
}

export function PhoneStarting({
  words,
  slow,
  percent,
}: {
  words: string
  slow?: string
  percent?: number
}) {
  return (
    <div className="phone-starting" role="status" tabIndex={-1} data-phone-focus="">
      <span
        className="phone-bar"
        data-moving={percent === undefined || undefined}
        aria-hidden="true"
      >
        <span
          style={
            percent === undefined ? undefined : { transform: `scaleX(${percent / 100})` }
          }
        />
      </span>
      <span>{words}</span>
      {slow ? <span className="phone-slow">{slow}</span> : null}
    </div>
  )
}

export function WaitingPhone({
  phone,
  power,
  install,
  isAlreadyOn = false,
  isTouchLost = false,
  pose = newPose,
  isSlow,
  trouble,
  onStart,
}: {
  phone: Phone | undefined
  power: Exclude<PhonePower, "on">
  install?: PhoneInstall
  isAlreadyOn?: boolean
  isTouchLost?: boolean
  pose?: Pose
  isSlow: boolean
  trouble?: Trouble
  onStart: () => void
}) {
  const name = phone?.name ?? "iPhone"
  const place = useFoldSpace({ model: phone?.model, ...pose })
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
        <PhoneStarting
          words={wordsOf(power, isAlreadyOn || install !== undefined, isTouchLost)}
          slow={
            isSlow && power === "starting"
              ? isAlreadyOn
                ? slowWords
                : "The first start can take a few minutes"
              : undefined
          }
          percent={install?.percent}
        />
      )}
    </>
  )
  return phone?.model?.folds ? (
    <div className="phone-stage">
      <FoldBody
        place={place}
        degrees={pose.degrees}
        side={isShut(pose.degrees) ? "outside" : "inside"}
      />
      <UponFold place={place}>{inside}</UponFold>
    </div>
  ) : (
    <PhoneBody phone={phone} size={pose.size} roll={pose.roll}>
      <Upright roll={pose.roll}>{inside}</Upright>
    </PhoneBody>
  )
}
