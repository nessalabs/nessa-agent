import type { CloudLimit, LimitReached } from "./refusal"

const reached: Readonly<Record<CloudLimit, string>> = {
  account: "Your Nessa Cloud account has reached a limit.",
  stored_bytes: "Your Nessa Cloud storage is full.",
  pages: "You’ve published as many pages as your plan allows.",
  live_bytes: "What people share on this page has no more room.",
  people_at_once: "As many people are on this page as fit at once.",
  publishes_per_day: "You’ve published as often as you can today.",
  page_opens_per_day: "Your pages were opened as often as they can be today.",
  live_seconds_per_month: "Your live time for this month is used up.",
  devices: "Your account has as many devices as it can.",
  webhook_addresses: "This computer has as many webhook addresses as it can.",
  page_size: "It’s too big for a page.",
  saved_versions: "It has as many versions as it can keep.",
  library: "Your Library is full.",
  artifact_storage: "Your artifacts have no more room.",
}

export const storageFull = reached.stored_bytes
export const higherPlanHelps = "A higher plan allows more."

const resetTime = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  hour: "numeric",
  minute: "2-digit",
})

export function limitHelp({
  tierHelps,
  whileNew,
  resetsAt,
}: LimitReached): string | undefined {
  const words = [
    resetsAt === undefined
      ? undefined
      : `You can go on from ${resetTime.format(resetsAt).replaceAll(" ", "\u00a0")}.`,
    whileNew ? "New accounts start with less." : undefined,
    tierHelps ? higherPlanHelps : undefined,
  ].filter((each) => each !== undefined)
  return words.length === 0 ? undefined : words.join(" ")
}

export function limitWords(refusal: LimitReached): string {
  return [reached[refusal.limit], limitHelp(refusal)].filter(Boolean).join(" ")
}
