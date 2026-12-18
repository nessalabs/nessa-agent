/**
 * The decisions agents in the sample workspace wait on, by chat: what the
 * Decisions view and the chats' pointers to it show in a preview. They run
 * from a quick yes or no to a technical choice with every fact an agent can
 * give, so the view is seen at each depth. A chat listed here waits on the
 * person (`needs-you`), as a chat whose agent asked does.
 */
import type { TranscriptQuestion } from "../../model/transcript"
import type { OwnerAsk } from "../../model/workspace-index"

export const sampleAsks: Readonly<Record<string, OwnerAsk>> = {
  "rate-limit": {
    askId: "sample-rate-limit",
    question: "Where should the rate limit be counted?",
    summary:
      "Clients get 429s with no hint of when to retry. Adding RateLimit headers means one place has to own the count, and today three could.",
    choices: [
      {
        label: "In the gateway",
        consequence: "One counter per client, before any agent work starts.",
        effort: "small",
        undo: "easy",
        pros: ["Headers are exact", "One file changes"],
        cons: ["Resets when the gateway restarts"],
        detail:
          "The gateway already sees every request before an agent runs, so it keeps one counter per client and writes all three headers from it.\n\n```mermaid\nsequenceDiagram\n  participant C as Client\n  participant G as Gateway\n  participant A as Agent\n  C->>G: request\n  G->>G: count + 1\n  alt under the limit\n    G->>A: run\n    A-->>G: result\n    G-->>C: 200, RateLimit-Remaining\n  else over the limit\n    G-->>C: 429, RateLimit-Reset\n  end\n```\n\nA restart forgets the count, which only ever lets a client in early, never late.",
      },
      {
        label: "In the event store",
        consequence: "The count survives restarts and is shared by every gateway.",
        effort: "medium",
        undo: "costly",
        pros: ["Survives restarts", "Works with several gateways"],
        cons: ["A write on every request", "Needs a schema upgrade"],
        detail:
          "Every request appends to the event store before it runs. The count is right across restarts and across gateways, but each request now waits on a write, and the store needs a new table. Worth it once installs run more than one gateway; today none do.",
      },
      {
        label: "At the proxy",
        consequence:
          "The proxy counts and adds the headers; the gateway never sees them.",
        effort: "large",
        undo: "costly",
        pros: ["No gateway code"],
        cons: ["Only works behind our proxy", "Local installs get no limit"],
      },
    ],
    recommended: 0,
    reason:
      "There is one gateway per install today, and a restart forgetting the count only ever lets a client in early. Moving it later is a single function.",
    background:
      'Clients that hit the limit get a bare `429` today, so the SDK retries at once and hits it again.\n\nThe RateLimit header draft asks for three headers:\n\n- `RateLimit-Limit`, the requests allowed in the window\n- `RateLimit-Remaining`, what is left\n- `RateLimit-Reset`, seconds until the window resets\n\nAll three must come from the same count, or a client is told it has room it does not have.\n\n```mermaid\nxychart-beta\n  title "429s a day, last week"\n  x-axis [Mon, Tue, Wed, Thu, Fri, Sat, Sun]\n  y-axis "429s" 0 --> 1400\n  bar [310, 420, 980, 1240, 870, 160, 120]\n```',
    steps: [
      "Read the 429 path in the gateway",
      "Found three places that could own the count",
      "Checked which of them survive a restart",
      "Drafted the headers for the gateway option",
    ],
    autoPick: "never",
  },
  "tauri-bump": {
    askId: "sample-tauri-bump",
    question: "Bump Tauri to 2.4 before or after 0.9 ships?",
    summary:
      "2.4 fixes the WebKit focus bug in the composer, but it also changes how the updater signs builds.",
    choices: [
      {
        label: "After 0.9",
        consequence: "0.9 ships on the build we have tested; the bump lands next week.",
        undo: "easy",
      },
      {
        label: "Before 0.9",
        consequence:
          "0.9 gets the focus fix, and the release waits about two days for signing tests.",
        undo: "costly",
      },
    ],
    recommended: 0,
    reason:
      "The focus bug has a workaround, and a signing change is the riskiest thing to add the week of a release.",
  },
  "intro-sound": {
    askId: "sample-intro-sound",
    question: "Play the intro sound on first launch?",
    choices: [
      { label: "Play it", consequence: "Quiet, once, and never again.", undo: "easy" },
      {
        label: "Leave it off",
        consequence: "People can turn it on in Settings.",
        undo: "easy",
      },
    ],
    recommended: 1,
    reason: "Most first launches happen in an office.",
  },
  "nas-backup": {
    askId: "sample-nas-backup",
    question: "Delete the 2023 snapshots to make room on B2?",
    summary:
      "The bucket is at 96%. Tonight's backup needs about 180 GB more than is free.",
    choices: [
      {
        label: "Delete 2023",
        consequence: "Frees 410 GB. Those snapshots are gone for good.",
        undo: "no",
      },
      {
        label: "Raise the cap",
        consequence: "Adds about $4 a month; nothing is deleted.",
        undo: "easy",
      },
    ],
    recommended: 0,
    reason:
      "Every file in 2023 is also in the 2024 snapshots, and the cap went up twice this year already.",
  },
}

/**
 * The questions agents in the sample workspace asked with their own question
 * tool, by chat: each thing asked is its own page in the Decisions view.
 */
export const sampleQuestions: Readonly<Record<string, TranscriptQuestion>> = {
  "release-notes": {
    key: "sample-release-notes",
    executionId: "release-notes-turn",
    questionId: "release-notes-ask",
    message: "Before I publish the 0.9 notes I need three answers from you.",
    questions: [
      {
        key: "where",
        prompt: "Where should the notes land first?",
        header: "Where",
        multiSelect: false,
        freeText: true,
        required: false,
        options: [
          {
            value: "staging",
            label: "Staging",
            description: "The staging docs site first",
          },
          {
            value: "production",
            label: "Production",
            description: "Straight to the public changelog",
          },
          {
            value: "both",
            label: "Both",
            description: "Staging now, production after a look",
          },
        ],
      },
      {
        key: "when",
        prompt: "When should they ship?",
        header: "When",
        multiSelect: false,
        freeText: true,
        required: false,
        options: [
          {
            value: "today",
            label: "Today",
            description: "Goes out with this afternoon's build",
          },
          {
            value: "tomorrow",
            label: "Tomorrow",
            description: "Leaves a day for review",
          },
          {
            value: "patch",
            label: "With 0.9.1",
            description: "Bundled with the next patch",
          },
        ],
      },
      {
        key: "who",
        prompt: "Who should hear about it?",
        header: "Who",
        multiSelect: false,
        freeText: true,
        required: false,
        options: [
          { value: "ops", label: "Ops", description: "Posted in #ops only" },
          {
            value: "everyone",
            label: "Everyone",
            description: "Posted in #general and emailed",
          },
          { value: "nobody", label: "Nobody yet", description: "Published quietly" },
        ],
      },
    ],
  },
}
