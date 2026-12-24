/**
 * Who views a chat or an issue: the person who owns it, or someone it is
 * shared with, at the access the newest `shares.listReceived` answer gives them.
 * The one chat view and the one issue view offer their controls only through
 * `offers`, so a control only the owner has is never offered to a share.
 */
export type Viewer = "owner" | "read" | "comment" | "use"

/** What a viewer may do in the one view of a chat or an issue. */
export interface Offers {
  /** Leave a note the agent never acts on (a chat), or comment (an issue). */
  readonly comment: boolean
  /** Send a turn the agent acts on. */
  readonly send: boolean
  /**
   * Everything only the owner does: stop a turn, change the model or the
   * access, answer approvals and questions, rename, the chat's and the
   * issue's menus, and an issue's status, hand-off, helpers and sub-issues.
   */
  readonly own: boolean
}

const table: Readonly<Record<"conversation" | "issue", Record<Viewer, Offers>>> = {
  conversation: {
    owner: { comment: false, send: true, own: true },
    use: { comment: false, send: true, own: false },
    comment: { comment: true, send: false, own: false },
    read: { comment: false, send: false, own: false },
  },
  issue: {
    owner: { comment: true, send: false, own: true },
    use: { comment: true, send: false, own: false },
    comment: { comment: true, send: false, own: false },
    read: { comment: false, send: false, own: false },
  },
}

const nothing: Offers = { comment: false, send: false, own: false }

/** What the one view offers `viewer`; nothing once their share ended. */
export function offers(work: "conversation" | "issue", viewer: Viewer | "ended"): Offers {
  return viewer === "ended" ? nothing : table[work][viewer]
}
