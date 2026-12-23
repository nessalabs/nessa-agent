import { Refusal } from "./call-errors.js"
import type { Follower } from "./connection-follows.js"
import { following } from "./following.js"

const TOLD_NOTHING = "Nothing is told to this client, so it cannot follow"

export const noFollows: Follower = {
  follow({ method }, options) {
    const link = {
      watch(heard: { gone(refusal: unknown): void }) {
        const facts = { message: TOLD_NOTHING, listed: false }
        heard.gone(new Refusal(method, "not_supported", "no", facts))
        return () => {}
      },
      open: () => {},
      stop: () => {},
    }
    return following(link, { after: () => () => {}, chance: () => 0 }, options)
  },
}
