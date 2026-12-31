import { describe, expect, it } from "vitest"
import { checkReachable } from "../../../model/check-reachable"
import { emptyTranscript, messageText, type TurnMessage } from "../../model/transcript"
import {
  quotedMessageOf,
  quotedMessageText,
  type QuotedSelection,
} from "../../../../conversation"
import type { DraftImage, DraftImageLimits } from "../../model/draft-images"
import { listedWorkspace, testIndex } from "../../testing"
import {
  entry,
  forgetSession,
  letGoOfDrafts,
  rehomeDraft,
  withPanes,
  type ComposerSelection,
  type WorkspaceState,
} from "../workspace-state"
import {
  composerQuoteAdded,
  composerQuoteEdited,
  composerQuoteRemoved,
  composerTextChanged,
  messageSent,
  sendFailed,
  unsentDiscarded as unsentDiscardedWithin,
} from "./sessions"
import { indexLoaded, transcriptLoaded } from "./updates"

const imageLimits: DraftImageLimits = {
  images: 10,
  bytes: 100,
  totalBytes: 1_000,
  types: ["image/png"],
  files: 10,
  fileBytes: 1_000,
}
const unsentDiscarded = (
  state: WorkspaceState,
  unsent: { sessionId: string; messageId: string },
) => unsentDiscardedWithin(state, unsent, imageLimits)

const SESSION = "c"

interface Pressed {
  readonly message: TurnMessage
  readonly selection: ComposerSelection
}

interface World {
  readonly workspace: WorkspaceState
  readonly pressed: readonly Pressed[]
  readonly added: number
  readonly removed: readonly string[]
  readonly sends: number
}

type Action =
  | { kind: "add" }
  | { kind: "edit"; quoteId: string }
  | { kind: "remove"; quoteId: string }
  | { kind: "type"; text: string }
  | { kind: "press" }
  | { kind: "admit"; index: number }
  | { kind: "refuse"; messageId: string }

const MOST_ADDED = 3
const MOST_SENDS = 2

const start: World = {
  workspace: transcriptLoaded(
    indexLoaded(listedWorkspace, { index: testIndex(), draftId: "unused", read: "r" }),
    { transcript: { ...emptyTranscript(SESSION), revision: 1 } },
  ),
  pressed: [],
  added: 0,
  removed: [],
  sends: 0,
}

const held = (world: World): readonly QuotedSelection[] =>
  entry(world.workspace.composerQuotes, SESSION) ?? []

const outbox = (world: World): readonly TurnMessage[] =>
  entry(world.workspace.outbox, SESSION) ?? []

function actions(world: World): readonly Action[] {
  const quotes = held(world)
  return [
    ...(world.added < MOST_ADDED ? [{ kind: "add" as const }] : []),
    ...quotes.flatMap((quote) => [
      { kind: "edit" as const, quoteId: quote.id },
      { kind: "remove" as const, quoteId: quote.id },
    ]),
    { kind: "type", text: "" },
    { kind: "type", text: "words" },
    ...(world.sends < MOST_SENDS ? [{ kind: "press" as const }] : []),
    ...world.pressed.map((_, index) => ({ kind: "admit" as const, index })),
    ...outbox(world)
      .filter((message) => message.delivery?.state === "sending")
      .map((message) => ({ kind: "refuse" as const, messageId: message.id })),
  ]
}

function step(world: World, action: Action): World | undefined {
  const workspace = world.workspace
  switch (action.kind) {
    case "add": {
      const id = `q${world.added}`
      return {
        ...world,
        added: world.added + 1,
        workspace: composerQuoteAdded(workspace, {
          sessionId: SESSION,
          quote: { id, quote: `passage ${id}`, comment: id },
        }),
      }
    }
    case "edit":
      return {
        ...world,
        workspace: composerQuoteEdited(workspace, {
          sessionId: SESSION,
          quoteId: action.quoteId,
          comment: `${quoteOf(held(world).find((quote) => quote.id === action.quoteId)?.comment ?? "")} edited`,
        }),
      }
    case "remove":
      return {
        ...world,
        removed: [
          ...world.removed,
          ...held(world)
            .filter((quote) => quote.id === action.quoteId)
            .map((quote) => quoteOf(quote.comment)),
        ],
        workspace: composerQuoteRemoved(workspace, {
          sessionId: SESSION,
          quoteId: action.quoteId,
        }),
      }
    case "type":
      return {
        ...world,
        workspace: composerTextChanged(workspace, {
          sessionId: SESSION,
          text: action.text,
        }),
      }
    case "press": {
      const draft = entry(workspace.composerText, SESSION)
      const quotes = held(world)
      const text = quotedMessageText(quotes, draft?.text ?? "")
      if (!text) return undefined
      const message: TurnMessage = {
        id: `m${world.sends}`,
        role: "user",
        at: 1,
        parts: [{ kind: "text", text }],
        delivery: { state: "sending" },
      }
      return {
        ...world,
        sends: world.sends + 1,
        pressed: [
          ...world.pressed,
          {
            message,
            selection: { draft, imageIds: [], quoteIds: quotes.map((quote) => quote.id) },
          },
        ],
      }
    }
    case "admit": {
      const pressed = world.pressed[action.index]
      return {
        ...world,
        pressed: world.pressed.filter((_, index) => index !== action.index),
        workspace: messageSent(workspace, {
          sessionId: SESSION,
          message: pressed.message,
          initiator: "person",
          selection: pressed.selection,
        }),
      }
    }
    case "refuse":
      return {
        ...world,
        workspace: unsentDiscarded(
          sendFailed(workspace, {
            sessionId: SESSION,
            messageId: action.messageId,
            reason: "unavailable",
          }),
          { sessionId: SESSION, messageId: action.messageId },
        ),
      }
  }
}

const passagesOf = (message: TurnMessage) =>
  quotedMessageOf(messageText(message))?.passages ?? []

const comments = (world: World) => [
  ...held(world).map((quote) => quote.comment),
  ...outbox(world).flatMap((message) =>
    passagesOf(message).map((passage) => passage.comment),
  ),
]

const quoteOf = (comment: string) => comment.split(" ")[0]

describe("quotes on a composer's next message", () => {
  it("[QUOTE-003|test|composer-quote-states] are each in the composer or in one message, never both, never lost, and only those the person saw go", () => {
    const result = checkReachable<World, Action>({
      initial: start,
      actions,
      step,
      key: (world) =>
        JSON.stringify([
          world.workspace.composerQuotes,
          world.workspace.composerText,
          outbox(world).map((message) => [
            message.id,
            messageText(message),
            message.delivery?.state,
          ]),
          world.pressed.map((pressed) => pressed.message.id),
          world.added,
          world.removed,
          world.sends,
        ]),
      maxStates: 200_000,
      invariants: [
        {
          name: "each quote shows once",
          check: (world) => {
            const shown = comments(world).map(quoteOf)
            return new Set(shown).size === shown.length
          },
        },
        {
          name: "no quote is lost",
          check: (world) => {
            const shown = new Set(comments(world).map(quoteOf))
            for (let index = 0; index < world.added; index += 1) {
              const id = `q${index}`
              if (!shown.has(id) && !world.removed.includes(id)) return false
            }
            return true
          },
        },
        {
          name: "an admitted message carries exactly the quotes its press saw",
          check: (world) =>
            outbox(world).every((message) =>
              passagesOf(message).every((passage) =>
                passage.quote.startsWith("passage "),
              ),
            ),
        },
      ],
    })
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(1_000)
  })

  it("[QUOTE-003|test|composer-quote-states] are taken by a press only when the composer still holds what it showed", () => {
    const one = composerQuoteAdded(start.workspace, {
      sessionId: SESSION,
      quote: { id: "q", quote: "passage", comment: "why" },
    })
    const text = quotedMessageText(held({ ...start, workspace: one }), "")
    const message: TurnMessage = {
      id: "m",
      role: "user",
      at: 1,
      parts: [{ kind: "text", text }],
      delivery: { state: "sending" },
    }
    const later = composerQuoteAdded(one, {
      sessionId: SESSION,
      quote: { id: "r", quote: "another", comment: "" },
    })
    const stale = messageSent(later, {
      sessionId: SESSION,
      message,
      initiator: "person",
      selection: { draft: undefined, imageIds: [], quoteIds: ["q"] },
    })
    expect(stale).toBe(later)
    const edited = composerQuoteEdited(one, {
      sessionId: SESSION,
      quoteId: "q",
      comment: "why not",
    })
    expect(
      messageSent(edited, {
        sessionId: SESSION,
        message,
        initiator: "person",
        selection: { draft: undefined, imageIds: [], quoteIds: ["q"] },
      }),
    ).toBe(edited)
    const taken = messageSent(one, {
      sessionId: SESSION,
      message,
      initiator: "person",
      selection: { draft: undefined, imageIds: [], quoteIds: ["q"] },
    })
    expect(taken.composerQuotes).toEqual({})
    expect(passagesOf(taken.outbox[SESSION][0])).toEqual([
      { quote: "passage", comment: "why" },
    ])
  })

  it("[PAGEPOINT-004|test|picture-follows-element] an element comes back with its picture when its message is let go", () => {
    const passage = { quote: "button “Save”", comment: "blue", kind: "element" } as const
    const picture = {
      id: "p",
      kind: "image",
      name: "p.png",
      mimeType: "image/png",
      size: 1,
      url: "blob:p",
    } satisfies DraftImage
    const held = composerQuoteAdded(
      { ...start.workspace, composerImages: { [SESSION]: [picture] } },
      { sessionId: SESSION, quote: { id: "q", ...passage, pictureId: "p" } },
    )
    const text = quotedMessageText([passage], "")
    const sent = messageSent(held, {
      sessionId: SESSION,
      message: { id: "m", role: "user", at: 1, parts: [{ kind: "text", text }] },
      initiator: "person",
      selection: { draft: undefined, imageIds: ["p"], quoteIds: ["q"] },
    })
    expect(sent.composerImages).toEqual({})
    const back = unsentDiscarded(
      sendFailed(sent, { sessionId: SESSION, messageId: "m", reason: "unavailable" }),
      { sessionId: SESSION, messageId: "m" },
    )
    expect(back.composerQuotes[SESSION]).toMatchObject([{ ...passage, pictureId: "p" }])
    const other = { ...picture, id: "p2" }
    const beside = unsentDiscarded(
      {
        ...sendFailed(sent, {
          sessionId: SESSION,
          messageId: "m",
          reason: "unavailable",
        }),
        composerImages: { [SESSION]: [other] },
      },
      { sessionId: SESSION, messageId: "m" },
    )
    expect(entry(beside.composerImages, SESSION)?.map(({ id }) => id)).toEqual([
      "p",
      "p2",
    ])
    const full = unsentDiscarded(
      {
        ...sendFailed(sent, {
          sessionId: SESSION,
          messageId: "m",
          reason: "unavailable",
        }),
        composerImages: {
          [SESSION]: Array.from({ length: imageLimits.images }, (_, at) => ({
            ...other,
            id: `held${at}`,
          })),
        },
      },
      { sessionId: SESSION, messageId: "m" },
    )
    expect(entry(full.composerImages, SESSION)).toHaveLength(imageLimits.images)
    expect(full.composerQuotes[SESSION]).toHaveLength(1)
    const removed = composerQuoteRemoved(back, {
      sessionId: SESSION,
      quoteId: "m:quote:0",
    })
    expect(entry(removed.composerImages, SESSION)).toBeUndefined()
  })

  it("[QUOTE-003|test|composer-quote-states] come back to the composer with the words when the person lets a refused message go", () => {
    const one = composerQuoteAdded(start.workspace, {
      sessionId: SESSION,
      quote: { id: "q", quote: "passage", comment: "why" },
    })
    const message: TurnMessage = {
      id: "m",
      role: "user",
      at: 1,
      parts: [
        {
          kind: "text",
          text: quotedMessageText([{ quote: "passage", comment: "why" }], "fix it"),
        },
      ],
      delivery: { state: "sending" },
    }
    const typed = composerTextChanged(one, { sessionId: SESSION, text: "fix it" })
    const sent = messageSent(typed, {
      sessionId: SESSION,
      message,
      initiator: "person",
      selection: {
        draft: entry(typed.composerText, SESSION),
        imageIds: [],
        quoteIds: ["q"],
      },
    })
    expect(sent.composerQuotes).toEqual({})
    const back = unsentDiscarded(
      sendFailed(sent, { sessionId: SESSION, messageId: "m", reason: "unavailable" }),
      { sessionId: SESSION, messageId: "m" },
    )
    expect(back.composerQuotes[SESSION]).toEqual([
      { id: "m:quote:0", quote: "passage", comment: "why" },
    ])
    expect(back.composerText[SESSION]?.text).toBe("fix it")

    const full = Array.from({ length: 8 }, (_, index) => ({
      id: `held${index}`,
      quote: `held ${index}`,
      comment: "",
    })).reduce(
      (state, quote) => composerQuoteAdded(state, { sessionId: SESSION, quote }),
      sent,
    )
    const merged = unsentDiscarded(
      sendFailed(full, { sessionId: SESSION, messageId: "m", reason: "unavailable" }),
      { sessionId: SESSION, messageId: "m" },
    )
    expect(merged.composerQuotes[SESSION]?.map((quote) => quote.id)).toEqual([
      "m:quote:0",
      ...Array.from({ length: 8 }, (_, index) => `held${index}`),
    ])
  })

  it("[QUOTE-003|test|composer-quote-states] are kept only for a session the window holds, and an edit or removal of one gone does nothing", () => {
    const quote = { id: "q", quote: "passage", comment: "" }
    expect(composerQuoteAdded(start.workspace, { sessionId: "missing", quote })).toBe(
      start.workspace,
    )
    expect(
      composerQuoteEdited(start.workspace, {
        sessionId: SESSION,
        quoteId: "q",
        comment: "x",
      }),
    ).toBe(start.workspace)
    expect(
      composerQuoteRemoved(start.workspace, { sessionId: SESSION, quoteId: "q" }),
    ).toBe(start.workspace)
  })

  it("[QUOTE-003|test|composer-quote-states] go wherever the composer's images go when a session or draft is forgotten, let go or rehomed", () => {
    const ids = [SESSION, "unused", "moved"]
    const seeded: WorkspaceState = {
      ...start.workspace,
      composerImages: Object.fromEntries(
        [SESSION, "unused"].map((id) => [
          id,
          [{ id, kind: "image", name: "a.png", mimeType: "image/png", size: 1, url: id }],
        ]),
      ),
      composerQuotes: Object.fromEntries(
        [SESSION, "unused"].map((id) => [id, [{ id, quote: "passage", comment: "" }]]),
      ),
    } as WorkspaceState
    const steps = [
      forgetSession(seeded, SESSION),
      letGoOfDrafts(seeded, ["unused"]),
      rehomeDraft(seeded, "unused", "moved"),
      withPanes(seeded, null),
    ]
    for (const state of steps)
      for (const id of ids)
        expect([id, Object.hasOwn(state.composerQuotes, id)]).toEqual([
          id,
          Object.hasOwn(state.composerImages, id),
        ])
  })
})
