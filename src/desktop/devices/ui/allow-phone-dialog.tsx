import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { KeyFingerprint } from "@nessa-ui/react/key-fingerprint"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { useState } from "react"
import { useNow } from "../../../clock"
import type { Approval, Enrollment, Outcome } from "../../settings/model/linked-devices"
import { ago } from "../../workspace/model/decisions"
import {
  allowPhoneText,
  allowShown,
  type AllowStep,
  type IntroducedPhone,
} from "../model/introduced-phones"
import { allowAnswer, declineAnswer, type AllowAnswer } from "../model/phone-answers"
import { DialogAlert } from "../../ui/dialog-alert"
import "./allow-phone-dialog.css"

export interface AllowPhoneActions {
  allow(phone: IntroducedPhone): Promise<Outcome<Approval>>
  decline(phone: IntroducedPhone): Promise<Outcome<Enrollment>>
}

export function AllowPhoneDialog({
  phone,
  ...props
}: {
  phone: IntroducedPhone | null
  actions: AllowPhoneActions
  onClose: () => void
  onSettled?: () => void
}) {
  return phone ? <AllowPhone key={phone.invitationId} phone={phone} {...props} /> : null
}

function AllowPhone({
  phone,
  actions,
  onClose,
  onSettled,
}: {
  phone: IntroducedPhone
  actions: AllowPhoneActions
  onClose: () => void
  onSettled?: () => void
}) {
  const now = useNow(1_000)
  const [step, setStep] = useState<AllowStep>({ kind: "idle" })
  const shown = allowShown(step, phone, now)
  const busy = shown.kind === "allowing" || shown.kind === "declining"
  const settle = (answer: AllowAnswer) => {
    onSettled?.()
    if (answer.done) onClose()
    else setStep({ kind: "failed", sentence: answer.sentence })
  }
  const allow = () => {
    setStep({ kind: "allowing" })
    void actions.allow(phone).then((outcome) => settle(allowAnswer(outcome)))
  }
  const decline = () => {
    setStep({ kind: "declining" })
    void actions.decline(phone).then((outcome) => settle(declineAnswer(outcome)))
  }
  const said =
    shown.kind === "allowing"
      ? allowPhoneText.allowing
      : shown.kind === "declining"
        ? allowPhoneText.declining
        : shown.kind === "expired"
          ? allowPhoneText.expired
          : null
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      size="md"
      title={allowPhoneText.title(phone.deviceName)}
      description={allowPhoneText.body}
      data-allow-phone={phone.invitationId}
      data-allow-phone-state={shown.kind}
      footer={
        <>
          <Button
            type="button"
            variant="outline"
            disabled={busy}
            onClick={decline}
            data-allow-phone-action="decline"
          >
            {allowPhoneText.decline}
          </Button>
          {shown.kind === "expired" ? null : (
            <Button
              type="button"
              disabled={busy}
              onClick={allow}
              data-allow-phone-action="allow"
            >
              {allowPhoneText.allow}
            </Button>
          )}
        </>
      }
    >
      <div className="allow-phone">
        <SettingsGroup surface="flat">
          <SettingsRow
            label="Device"
            control={<span className="allow-phone-value">{phone.deviceName}</span>}
          />
          <SettingsRow
            label="Platform"
            control={<span className="allow-phone-value">{phone.platform}</span>}
          />
          <SettingsRow
            label="Requested"
            control={
              <span className="allow-phone-value">{ago(phone.requestedAtMs, now)}</span>
            }
          />
        </SettingsGroup>
        <div className="allow-phone-fingerprint" data-allow-phone-fingerprint>
          <p>{allowPhoneText.check}</p>
          <KeyFingerprint value={phone.shortFingerprint} />
        </div>
        {shown.kind === "failed" ? (
          <DialogAlert data-allow-phone-said="">{shown.sentence}</DialogAlert>
        ) : said !== null ? (
          <p className="allow-phone-said" role="status" data-allow-phone-said>
            {said}
          </p>
        ) : null}
      </div>
    </Dialog>
  )
}

export default AllowPhoneDialog
