import { newlyWaiting, type IntroducedPhone } from "../model/introduced-phones"

export type PhoneNotifier = (phone: IntroducedPhone) => void

export function phoneNoticeText(phone: IntroducedPhone): string {
  return `“${phone.deviceName}” wants to use this Mac`
}

export function waitingPhoneNotices(
  notify: PhoneNotifier,
): (phones: readonly IntroducedPhone[]) => void {
  const seen = new Set<string>()
  return (phones) => {
    for (const phone of newlyWaiting(seen, phones)) {
      seen.add(phone.invitationId)
      notify(phone)
    }
  }
}

export function browserPhoneNotifier(openDevices: () => void): PhoneNotifier {
  return (phone) => {
    if (typeof Notification === "undefined" || Notification.permission !== "granted")
      return
    const notice = new Notification(phoneNoticeText(phone), {
      tag: `phone-${phone.invitationId}`,
    })
    notice.onclick = () => {
      openDevices()
      window.focus()
    }
  }
}
