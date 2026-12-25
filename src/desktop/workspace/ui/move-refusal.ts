import { channelFailure } from "../application/ports"

/** What a refused move says: the gateway's reason, in the window's words. */
export function moveRefusal(error: unknown): string {
  switch (channelFailure(error)) {
    case "holds-issues":
      return "Its issues can’t move with it yet."
    case "not_allowed":
      return "You’re not in that team any more."
    default:
      return "That didn’t go through. Try again."
  }
}
