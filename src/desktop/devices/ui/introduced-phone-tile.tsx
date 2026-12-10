/**
 * A phone signed in to the owner's Nessa Cloud account that asked to use
 * this Mac (ADR 2111), as the Devices list draws it first: the phone, its
 * name, the attention dot, and that it wants to connect. Selecting it opens
 * the Allow dialog.
 */
import { useNow } from "../../../clock"
import { ago } from "../../workspace/model/decisions"
import { allowPhoneText, type IntroducedPhone } from "../model/introduced-phones"
import { Tile } from "./device-tile"

export function IntroducedPhoneTile({
  phone,
  onOpen,
}: {
  phone: IntroducedPhone
  onOpen: (phone: IntroducedPhone) => void
}) {
  const now = useNow(30_000)
  return (
    <Tile
      art="phone"
      name={phone.deviceName}
      kind={allowPhoneText.waiting}
      status="waiting"
      footer={<span>Requested {ago(phone.requestedAtMs, now)}</span>}
      onClick={() => onOpen(phone)}
      data-devices-introduced={phone.invitationId}
    />
  )
}
