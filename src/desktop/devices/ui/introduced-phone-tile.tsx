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
