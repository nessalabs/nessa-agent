import type { BookmarkFollower, BookmarksPort } from "../application/bookmarks"
import { expected, noBookmarks, type Bookmarks } from "../model/bookmarks"

export function sampleBookmarks(first: Bookmarks = noBookmarks): BookmarksPort {
  const followers: BookmarkFollower[] = []
  let items = first
  let revision = 0
  return {
    follow(follower) {
      followers.push(follower)
      follower.told({ revision, items })
    },
    async change({ steps }) {
      items = expected(items, steps)
      revision += 1
      for (const follower of followers) follower.told({ revision, items })
      return { kind: "changed", revision }
    },
  }
}
