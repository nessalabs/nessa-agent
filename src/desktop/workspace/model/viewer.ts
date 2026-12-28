export type Viewer = "owner" | "read" | "comment" | "use"

export interface Offers {
  readonly comment: boolean
  readonly send: boolean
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

export function offers(work: "conversation" | "issue", viewer: Viewer | "ended"): Offers {
  return viewer === "ended" ? nothing : table[work][viewer]
}
