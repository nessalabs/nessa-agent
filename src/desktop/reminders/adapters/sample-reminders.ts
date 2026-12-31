import type { ReminderFollower, RemindersPort } from "../application/reminders"

export function sampleReminders(gatewayId: string): RemindersPort {
  const followers: ReminderFollower[] = []
  const items = new Map<string, number | null>()
  let revision = 0
  const told = (follower: ReminderFollower) =>
    follower.told(gatewayId, { revision, items: new Map(items) })
  return {
    follow(follower) {
      followers.push(follower)
      told(follower)
    },
    async change({ rawId, change }) {
      if (change.kind === "set") items.set(rawId, change.until)
      else items.delete(rawId)
      revision += 1
      followers.forEach(told)
      return { kind: "changed", revision }
    },
  }
}
