import type { Failure } from "../../toasts"
import {
  createReminders,
  type ReminderPlaces,
  type RemindersPort,
  type RemindersStore,
} from "../application/reminders"

const refusals: Readonly<Record<string, string>> = {
  reminder_session_not_found: "That chat is gone.",
  reminders_full: "Too many chats are set aside. Bring one back first.",
}

const notKept = (code: string | null): Failure => ({
  key: "reminders:not-kept",
  title: "Couldn’t change the reminder",
  body:
    code !== null && Object.hasOwn(refusals, code)
      ? refusals[code]
      : "Try again in a moment.",
})

export const windowReminders = (options: {
  readonly port: RemindersPort
  readonly places: ReminderPlaces
  readonly newId: () => string
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
  readonly raise: (failure: Failure) => void
}): RemindersStore =>
  createReminders({ ...options, notKept: (code) => options.raise(notKept(code)) })
