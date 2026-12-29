import { storedPreference } from "../../adapters/stored-preference"

export const signInsSeen = storedPreference<number>({
  key: "nessa.cloud.sign-ins-seen",
  parse: (stored) => {
    const until = typeof stored === "string" ? Number(stored) : 0
    return Number.isFinite(until) && until > 0 ? until : 0
  },
})
