/**
 * A notice for each phone that newly asks to use this Mac. Each snapshot of
 * `pairing.waiting` is the whole set still waiting; a phone is announced
 * the first time its request is seen, and not again for that request
 * (`[NINTRO-007|test|notice-only-for-new-requests]`).
 * Selecting the notice opens Devices, where the person allows or declines.
 *
 * The window says each one itself (`ui/phone-request-notices.tsx`, from the
 * same announcement). The desktop app's system notices are the host's, which
 * show only waiting reviews (`src-tauri/src/review_notices`); a phone's
 * system notice is shown where the webview has notifications of its own,
 * the browser preview.
 */
import { newlyWaiting, type IntroducedPhone } from "../model/introduced-phones"

/** Shows one phone's notice. */
export type PhoneNotifier = (phone: IntroducedPhone) => void

/** What a phone's notice says. */
export function phoneNoticeText(phone: IntroducedPhone): string {
  return `“${phone.deviceName}” wants to use this Mac`
}

/** Hears each snapshot and announces each request not seen before. */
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

/**
 * The browser's notifications, when permission is already granted: this
 * does not ask, as review notices do not. A click opens Devices.
 */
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
