import { edited, models, ran, text, type SampleSession } from "./sample-content"
import type { FilePart } from "../../model/transcript"
import type { SeededArtifact } from "./in-memory-artifacts"

export const tripArtifactId = "7a1bbc00a1b2c3d4e5f60718293a4b5c"
export const notesArtifactId = "7a1bbc01a1b2c3d4e5f60718293a4b5c"
export const tripSessionId = "trip-planner"
export const freshSessionId = "trip-fresh-chat"
export const askSessionId = "trip-publish-ask"

export const lisbonNotes = `# Lisbon notes

Three days in June, four people. The trip planner has the ideas and votes; this page keeps what we have decided.

## Where we stay

A two-bedroom flat in Alfama, a short walk from the cathedral. Check-in is from 15:00 on Friday, and the host can hold bags from noon.

## Getting around

- Metro from the airport takes about half an hour, with one change.
- Tram 28 is lovely and very full. Go before nine.
- Alfama is steep, so pack flat shoes.

## Still to decide

- [ ] Sintra on Sunday, or a slow morning by the river?
- [ ] Who cooks on Friday night?
- [x] Everyone lands before 14:00
`

const tripHtml = `<!doctype html>
<html lang="en">
<title>Trip planner</title>
<h1>Lisbon, June</h1>
</html>
`

const digest = (id: string) => `sha256:sample-${id}-v1`

const file = (id: string, name: string, mimeType: string, body: string): FilePart => ({
  kind: "file",
  artifactId: id,
  version: 1,
  name,
  digest: digest(id),
  mimeType,
  size: new TextEncoder().encode(body).byteLength,
})

const trip = file(tripArtifactId, "trip-planner.html", "text/html", tripHtml)
const notes = file(notesArtifactId, "lisbon-notes.md", "text/markdown", lisbonNotes)
const chatTitle = "Plan the Lisbon trip"
const minute = 60_000

export const pagesSeeds: readonly SeededArtifact[] = [
  {
    sessionId: tripSessionId,
    file: trip,
    text: tripHtml,
    listed: {
      kind: "page",
      reach: "own",
      publisher: "agent",
      agoMs: 2 * minute,
      channelId: "trips",
      chatTitle,
    },
    comments: [],
  },
  {
    sessionId: tripSessionId,
    file: notes,
    text: lisbonNotes,
    listed: {
      kind: "document",
      reach: "own",
      publisher: "agent",
      agoMs: 3 * minute,
      channelId: "trips",
      chatTitle,
    },
    comments: [],
  },
]

const runtime = {
  workspace: "/Users/sam/code/trips",
  modelName: "Claude Opus 5",
  contextWindowTokens: 1_000_000,
}

export const pagesSamples: readonly SampleSession[] = [
  {
    id: freshSessionId,
    channelId: "trips",
    title: "New chat",
    model: models.opus,
    status: "idle",
    updated: 40,
    started: 40,
    preview: "",
    runtime,
    lease: { state: "live", environment: "here" },
    published: [],
    messages: [],
  },
  {
    id: tripSessionId,
    channelId: "trips",
    title: chatTitle,
    model: models.opus,
    status: "idle",
    updated: 1,
    started: 30,
    preview: "The planner is ready to share.",
    pinned: true,
    runtime,
    lease: { state: "live", environment: "here" },
    published: [trip, notes],
    messages: [
      [
        "user",
        30,
        [
          text(
            "Four of us are going to Lisbon in June. Make a planner we can all fill in together, with votes and who books what.",
          ),
        ],
      ],
      [
        "agent",
        4,
        [
          edited("trip-planner.html", 214),
          ran("open trip-planner.html"),
          text(
            "Here it is. Everyone sees the same list, changes show up as people type, and when two people grab the same booking the first one gets it.",
          ),
          trip,
          text("I also put what’s decided so far in a doc:"),
          notes,
        ],
      ],
      ["user", 2, [text("Nice. Show the total cost per person too.")]],
      [
        "agent",
        1,
        [
          edited("trip-planner.html", 31, 4),
          text("Added under the bookings. Publish it when you want your friends in."),
          trip,
        ],
      ],
    ],
  },
  {
    id: askSessionId,
    channelId: "trips",
    title: "Publish the trip planner",
    model: models.opus,
    status: "needs-you",
    updated: 1,
    started: 6,
    preview: "Wants to publish Trip planner.",
    runtime,
    lease: { state: "live", environment: "here" },
    published: [trip],
    messages: [
      ["user", 6, [text("Put the trip planner online so Maya and Tom can join.")]],
      [
        "agent",
        1,
        [text("It’s ready to go up. I’ll share the link here once you say yes."), trip],
      ],
    ],
    approval: {
      id: "publish-trip",
      command: "Publish Trip planner at trip-planner-saurav.nessa.page",
      reason: "Anyone with the link can open it and edit it together.",
      origin: { kind: "agent" },
      options: [
        { id: "deny", label: "Not now", choice: "deny" },
        { id: "once", label: "Publish", choice: "once" },
      ],
      ask: "tool",
    },
  },
]
