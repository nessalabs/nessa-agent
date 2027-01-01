import type { FilePart } from "../../model/transcript"
import { sampleArtifactDigest } from "./sample-artifacts"
import { edited, models, ran, text, type SampleSession } from "./sample-content"
import type { SeededArtifact } from "./in-memory-artifacts"
import type { MoreSample } from "./sample-workspace"

const minute = 60_000
const day = 24 * 60 * minute
const channelId = "trips"
const tripSession = "trip-planner"
const sharedSession = "trip-shared-pages"
const askSession = "trip-publish-ask"
const chatTitle = "Plan the Lisbon trip"
const sharedTitle = "Pages for friends and the team"

export const tripArtifacts = {
  trip: "7a1bbc00a1b2c3d4e5f60718293a4b5c",
  notes: "7a1bbc01a1b2c3d4e5f60718293a4b5c",
  sprint: "7a1bbc06a1b2c3d4e5f60718293a4b5c",
  standup: "7a1bbc07a1b2c3d4e5f60718293a4b5c",
  duel: "7a1bbc08a1b2c3d4e5f60718293a4b5c",
  potluck: "7a1bbc09a1b2c3d4e5f60718293a4b5c",
  reading: "7a1bbc0aa1b2c3d4e5f60718293a4b5c",
} as const

const notesBody = `# Lisbon notes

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

function pageBody(title: string, rows: readonly string[]): string {
  return `<!doctype html>
<html lang="en">
<title>${title}</title>
<style>
  :root { color-scheme: light dark; }
  body { max-width: 460px; margin: 56px auto; padding: 0 24px; font: 15px/1.5 system-ui, sans-serif; }
  li { padding: 8px 0; }
</style>
<h1>${title}</h1>
<ul>${rows.map((row) => `<li>${row}</li>`).join("")}</ul>
</html>
`
}

const documentBody = (title: string, rows: readonly string[]) =>
  `# ${title}\n\n${rows.map((row) => `- ${row}`).join("\n")}\n`

const tripRows = [
  "Flat in Alfama, three nights",
  "Tram 28 before nine: 3 votes",
  "Sintra on Sunday: 2 votes",
  "Who books what: Maya has the flat",
  "Total per person: 312 euros",
  "Map: the flat, the cathedral, the tram stop",
] as const
const tripBodies = tripRows
  .slice(1)
  .map((_, index) => pageBody("Lisbon, June", tripRows.slice(0, index + 2)))

function file(
  artifactId: string,
  name: string,
  mimeType: string,
  body: string,
  version = 1,
): FilePart {
  return {
    kind: "file",
    artifactId,
    version,
    name,
    digest: sampleArtifactDigest(artifactId, version),
    mediaType: mimeType,
    size: new TextEncoder().encode(body).byteLength,
  }
}

const tripFile = (version: number) =>
  file(
    tripArtifacts.trip,
    "trip-planner.html",
    "text/html",
    tripBodies[version - 1] ?? "",
    version,
  )
const notes = file(tripArtifacts.notes, "lisbon-notes.md", "text/markdown", notesBody)

const shared = [
  page("sprint", "sprint-board", "Sprint board", 1, [
    "Publish flow: Maya",
    "Fix sign-in on phones: Tom",
    "Release notes: Sam",
  ]),
  document("standup", "standup-notes", "Standup notes", 6, [
    "Maya finished the publish flow",
    "Tom is testing on phones",
  ]),
  page("duel", "word-duel", "Word duel", 14, ["Sam: 42 points", "Priya: 39 points"]),
  page("potluck", "potluck-sign-up", "Potluck sign-up", 21, [
    "Salad: Priya",
    "Bread: Tom",
    "Dessert: open",
  ]),
  document("reading", "reading-club", "Reading club", 30, [
    "Next book: The Dispossessed",
    "We meet on the first Tuesday",
  ]),
]

function page(
  key: keyof typeof tripArtifacts,
  name: string,
  title: string,
  days: number,
  rows: readonly string[],
) {
  const body = pageBody(title, rows)
  const made = file(tripArtifacts[key], `${name}.html`, "text/html", body)
  return { kind: "page", days, body, file: made } as const
}

function document(
  key: keyof typeof tripArtifacts,
  name: string,
  title: string,
  days: number,
  rows: readonly string[],
) {
  const body = documentBody(title, rows)
  const made = file(tripArtifacts[key], `${name}.md`, "text/markdown", body)
  return { kind: "document", days, body, file: made } as const
}

function seeds(tripVersions: number): readonly SeededArtifact[] {
  const own = { reach: "own", publisher: "agent", channelId } as const
  return [
    {
      sessionId: tripSession,
      file: tripFile(1),
      text: tripBodies[0] ?? "",
      edits: tripBodies.slice(1, tripVersions).map((body) => ({ text: body })),
      listed: { ...own, kind: "page", agoMs: 2 * minute, chatTitle },
      comments: [],
    },
    {
      sessionId: tripSession,
      file: notes,
      text: notesBody,
      listed: { ...own, kind: "document", agoMs: 3 * minute, chatTitle },
      comments: [],
    },
    ...shared.map((each): SeededArtifact => ({
      sessionId: sharedSession,
      file: each.file,
      text: each.body,
      listed: {
        ...own,
        kind: each.kind,
        agoMs: each.days * day,
        chatTitle: sharedTitle,
      },
      comments: [],
    })),
  ]
}

const runtime = {
  workspace: "/Users/sam/code/trips",
  modelName: "Claude Opus 5",
  contextWindowTokens: 1_000_000,
}
const lease = { state: "live", environment: "here" } as const

function chats(tripVersions: number): readonly SampleSession[] {
  const trip = tripFile(tripVersions)
  return [
    {
      id: tripSession,
      channelId,
      title: chatTitle,
      model: models.opus,
      status: "idle",
      updated: 1,
      started: 30,
      preview: "The planner is ready to share.",
      pinned: true,
      runtime,
      lease,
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
          1,
          [
            edited("trip-planner.html", 214),
            ran("open trip-planner.html"),
            text(
              "Here it is. Everyone sees the same list, and when two people take the same booking the first one gets it.",
            ),
            trip,
            text("I also put what’s decided so far in a doc:"),
            notes,
          ],
        ],
      ],
    },
    {
      id: askSession,
      channelId,
      title: "Publish the trip planner",
      model: models.opus,
      status: "needs-you",
      updated: 1,
      started: 6,
      preview: "Wants to publish Trip planner.",
      runtime,
      lease,
      published: [trip],
      messages: [
        ["user", 6, [text("Put the trip planner online so Maya and Tom can join.")]],
        [
          "agent",
          1,
          [text("It’s ready to go up. I’ll share the link once you say yes."), trip],
        ],
      ],
      approval: {
        id: "publish-trip",
        command: "Publish Trip planner at trip-planner-sam.nessa.page",
        reason: "Anyone can open it and edit it together.",
        origin: { kind: "agent" },
        options: [
          { id: "deny", label: "Not now", choice: "deny" },
          { id: "once", label: "Publish", choice: "once" },
        ],
        ask: "tool",
        publish: {
          artifactId: tripArtifacts.trip,
          version: tripVersions,
          title: "Trip planner",
          kind: "app",
          access: "public",
          together: true,
          url: "https://trip-planner-sam.nessa.page",
        },
      },
    },
    {
      id: sharedSession,
      channelId,
      title: sharedTitle,
      model: models.opus,
      status: "idle",
      updated: 1440,
      started: 43200,
      preview: "The sprint board is up.",
      runtime,
      lease,
      published: shared.map((each) => each.file),
      messages: [["agent", 1440, [text("The sprint board is up.")]]],
    },
  ]
}

export function sampleTrips(
  tripVersions: number,
  isWriting = false,
): MoreSample & { readonly artifacts: readonly SeededArtifact[] } {
  return {
    channels: [
      {
        id: channelId,
        name: channelId,
        sectionId: "starred",
        topic: "Trips with friends",
        private: false,
      },
    ],
    samples: chats(tripVersions).map((chat) =>
      isWriting && chat.id === tripSession ? { ...chat, status: "running" } : chat,
    ),
    artifacts: seeds(tripVersions),
  }
}
