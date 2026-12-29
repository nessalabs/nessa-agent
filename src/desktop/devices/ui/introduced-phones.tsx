import { useState } from "react"
import type { DevicesGateway } from "../adapters/devices-gateway"
import type { IntroducedPhone } from "../model/introduced-phones"
import { AllowPhoneDialog } from "./allow-phone-dialog"
import { IntroducedPhoneTile } from "./introduced-phone-tile"

export function IntroducedPhones({
  phones,
  gateway,
  onSettled = () => {},
}: {
  phones: readonly IntroducedPhone[]
  gateway: Pick<DevicesGateway, "allow" | "alwaysAllow" | "decline">
  onSettled?: () => void
}) {
  const [asked, setAsked] = useState<IntroducedPhone | null>(null)
  return (
    <>
      {phones.map((phone) => (
        <IntroducedPhoneTile key={phone.invitationId} phone={phone} onOpen={setAsked} />
      ))}
      <AllowPhoneDialog
        phone={asked}
        actions={gateway}
        onClose={() => setAsked(null)}
        onSettled={onSettled}
      />
    </>
  )
}
