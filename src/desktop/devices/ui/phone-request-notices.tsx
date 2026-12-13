import { Button } from "@nessa-ui/react/button"
import { PortalContainerProvider } from "@nessa-ui/react/lib/portal-container"
import { useContext, useEffect, useState } from "react"
import { useNow } from "../../../clock"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import type { Approval, Enrollment, Outcome } from "../../settings/model/linked-devices"
import { waitingPhoneNotices } from "../adapters/phone-notices"
import {
  allowAnswer,
  allowPhoneText,
  declineAnswer,
  phonesToNotice,
  type IntroducedPhone,
} from "../model/introduced-phones"
import { AllowPhoneDialog } from "./allow-phone-dialog"
import { DevicesGatewayContext } from "./devices-context"
import "../../ui/notice-card.css"
import "./phone-request-notices.css"

export function PhoneRequestNotices({
  host,
  surface,
}: {
  host?: string
  surface: "window" | "browser"
}) {
  const gateway = useContext(DevicesGatewayContext)
  const [waiting, setWaiting] = useState<readonly IntroducedPhone[]>([])
  const [announced, setAnnounced] = useState<ReadonlySet<string>>(() => new Set())
  const [closed, setClosed] = useState<ReadonlySet<string>>(() => new Set())
  const [reviewing, setReviewing] = useState<IntroducedPhone | null>(null)
  const [layer, setLayer] = useState<HTMLDivElement | null>(null)
  const now = useNow(1_000)
  useEffect(() => {
    if (!gateway) return
    const announce = waitingPhoneNotices((phone) =>
      setAnnounced((last) => new Set(last).add(phone.invitationId)),
    )
    return gateway.onWaiting((phones) => {
      announce(phones)
      setWaiting(phones)
    })
  }, [gateway])
  if (!gateway) return null
  const close = (phone: IntroducedPhone) =>
    setClosed((last) => new Set(last).add(phone.invitationId))
  const shown = phonesToNotice(waiting, announced, closed, now)
  const actions = {
    allow: (phone: IntroducedPhone): Promise<Outcome<Approval>> =>
      gateway.allow(phone).then((outcome) => {
        if (allowAnswer(outcome).done) close(phone)
        return outcome
      }),
    decline: (phone: IntroducedPhone): Promise<Outcome<Enrollment>> =>
      gateway.decline(phone).then((outcome) => {
        if (declineAnswer(outcome).done) close(phone)
        return outcome
      }),
  }
  return (
    <div
      className="phone-requests"
      data-phone-requests
      data-host={host}
      data-surface={surface}
    >
      {shown.length > 0 ? (
        <section
          className="phone-requests-stack"
          aria-label={allowPhoneText.noticesLabel}
        >
          {shown.map((phone) => (
            <PhoneRequestNotice
              key={phone.invitationId}
              phone={phone}
              onReview={() => setReviewing(phone)}
              onDismiss={() => close(phone)}
            />
          ))}
        </section>
      ) : null}
      <div ref={setLayer} className="phone-requests-layer" />
      {layer ? (
        <PortalContainerProvider container={layer}>
          <AllowPhoneDialog
            phone={reviewing}
            actions={actions}
            onClose={() => setReviewing(null)}
          />
        </PortalContainerProvider>
      ) : null}
    </div>
  )
}

function PhoneRequestNotice({
  phone,
  onReview,
  onDismiss,
}: {
  phone: IntroducedPhone
  onReview: () => void
  onDismiss: () => void
}) {
  return (
    <div
      className="phone-request desktop-notice desktop-popover"
      data-state="open"
      data-phone-request={phone.invitationId}
      role="status"
    >
      <span className="phone-request-icon desktop-notice-mark" aria-hidden="true">
        <DesktopIcon name="phone" size={16} />
      </span>
      <div className="desktop-notice-words">
        <p className="phone-request-title desktop-notice-title">
          {allowPhoneText.notice(phone.deviceName)}
        </p>
        <p className="desktop-notice-body">{allowPhoneText.noticeBody}</p>
      </div>
      <Button
        type="button"
        size="sm"
        onClick={onReview}
        data-phone-request-action="review"
      >
        {allowPhoneText.review}
      </Button>
      <IconButton
        icon="close"
        size="sm"
        tone="faint"
        label={allowPhoneText.dismiss}
        onClick={onDismiss}
        data-phone-request-action="dismiss"
        data-notice-dismiss=""
      />
    </div>
  )
}
