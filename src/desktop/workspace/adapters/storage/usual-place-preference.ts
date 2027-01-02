import { storedPreference } from "../../../adapters/stored-preference"
import { followFeature } from "../../../app-mode"
import { parseUsualPlace } from "../../model/chat-base"

export const usualPlacePreference = storedPreference({
  key: "nessa.desktop.new-chats-work-in",
  parse: parseUsualPlace,
})

export function followStartsInOwnWorktree(listener: (own: boolean) => void): () => void {
  let isOffered = false
  const tell = () => listener(isOffered && usualPlacePreference.current() === "own")
  const unfollow = [
    followFeature("own-worktree", (on) => {
      isOffered = on
      tell()
    }),
    usualPlacePreference.follow(tell),
  ]
  return () => unfollow.forEach((stop) => stop())
}
