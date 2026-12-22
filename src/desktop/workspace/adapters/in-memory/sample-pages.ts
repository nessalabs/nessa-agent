import {
  tripArtifactId,
  notesArtifactId,
  tripSessionId,
  freshSessionId,
  askSessionId,
  lisbonNotes,
  untitledIds,
  sharedIds,
  sharedSessionId,
} from "../../../pages-mock/sample-ids"
import { edited, models, ran, text, type SampleSession } from "./sample-content"
import type { FilePart } from "../../model/transcript"
import type { SeededArtifact } from "./in-memory-artifacts"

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
const untitledText = "# Untitled\n"
const untitled = untitledIds.map((id) =>
  file(id, "untitled.md", "text/markdown", untitledText),
)
const chatTitle = "Plan the Lisbon trip"
const minute = 60_000
const day = 24 * 60 * minute

const simplePage = (title: string, rows: readonly string[]) => `<!doctype html>
<html lang="en">
<title>${title}</title>
<style>
  :root { color-scheme: light dark; }
  body { max-width: 460px; margin: 56px auto; padding: 0 24px; font: 15px/1.5 system-ui, sans-serif; }
  h1 { font-size: 24px; }
  li { padding: 8px 0; }
</style>
<h1>${title}</h1>
<ul>${rows.map((row) => `<li>${row}</li>`).join("")}</ul>
</html>
`
const simpleDoc = (title: string, rows: readonly string[]) =>
  `# ${title}\n\n${rows.map((row) => `- ${row}`).join("\n")}\n`

const shared = (
  [
    [
      "sprint",
      "sprint-board",
      "Sprint board",
      "page",
      1,
      ["Publish flow: Maya", "Fix sign-in on phones: Tom", "Release notes: Saurav"],
    ],
    [
      "standup",
      "standup-notes",
      "Standup notes",
      "document",
      6,
      ["Maya finished the publish flow", "Tom is testing on phones"],
    ],
    [
      "duel",
      "word-duel",
      "Word duel",
      "page",
      14,
      ["Saurav: 42 points", "Priya: 39 points"],
    ],
    [
      "potluck",
      "potluck-sign-up",
      "Potluck sign-up",
      "page",
      21,
      ["Salad: Priya", "Bread: Tom", "Dessert: open"],
    ],
    [
      "reading",
      "reading-club",
      "Reading club",
      "document",
      30,
      ["Next book: The Dispossessed", "We meet on the first Tuesday"],
    ],
  ] as const
).map(([key, name, title, kind, days, rows]) => {
  const page = kind === "page"
  const body = page ? simplePage(title, rows) : simpleDoc(title, rows)
  return {
    kind,
    days,
    body,
    file: file(
      sharedIds[key],
      `${name}.${page ? "html" : "md"}`,
      page ? "text/html" : "text/markdown",
      body,
    ),
  }
})
const sharedTitle = "Pages for friends and the team"

export const pagesSeeds: readonly SeededArtifact[] = [
  ...shared.map((each): SeededArtifact => ({
    sessionId: sharedSessionId,
    file: each.file,
    text: each.body,
    listed: {
      kind: each.kind,
      reach: "own",
      publisher: "agent",
      agoMs: each.days * day,
      channelId: "trips",
      chatTitle: sharedTitle,
    },
    comments: [],
  })),
  ...untitled.map((each): SeededArtifact => ({
    sessionId: freshSessionId,
    file: each,
    text: untitledText,
    listed: {
      kind: "document",
      reach: "own",
      publisher: "agent",
      agoMs: 0,
      channelId: "trips",
      chatTitle: "New chat",
    },
    comments: [],
  })),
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
    id: sharedSessionId,
    channelId: "trips",
    title: sharedTitle,
    model: models.opus,
    status: "idle",
    updated: 1440,
    started: 43200,
    preview: "The sprint board is up.",
    runtime,
    lease: { state: "live", environment: "here" },
    published: shared.map((each) => each.file),
    messages: [["agent", 1440, [text("The sprint board is up.")]]],
  },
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
    published: untitled,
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
