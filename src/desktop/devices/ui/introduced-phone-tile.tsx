import { useNow } from "../../../clock"
import { ago } from "../../model/when"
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
      kind={allowPhoneText.requested(ago(phone.requestedAtMs, now))}
      status="waiting"
      onClick={() => onOpen(phone)}
      data-devices-introduced={phone.invitationId}
    />
  )
}
