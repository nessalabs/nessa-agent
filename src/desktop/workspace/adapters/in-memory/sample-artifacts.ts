import type { FilePart } from "../../model/transcript"
import { models, read, text, type SampleSession } from "./sample-content"
import {
  sampleAgentExecution,
  type SeededArtifact,
  type SeededListing,
} from "./in-memory-artifacts"
import failingChecksJson from "./sample-failing-checks.investigation.json?raw"
import issuesDashboardJson from "./sample-issues.dashboard.json?raw"

const planMarkdown = `# Nessa secrets without a passphrase

People should never type a passphrase to use Nessa. A small broker process keeps every secret, its key held by the machine (keychain, TPM, Secure Enclave or a cloud key service), and agents use secrets through it without ever reading them. The broker speaks MCP, so anyone can swap in their own.

## How it works today

The vault key is derived from the passphrase, so the passphrase is the only thing that can open the vault. That is why Nessa has to ask for it on every launch.

- **What is in the vault.** GitHub tokens, the Boat connection, the voice OpenAI key, remote gateways, Nessa Cloud webhook keys and the inbox database key (crate \`nessa-vault\`, entries read through \`named_secret.rs\`).
- **How it opens.** Argon2id (64 MiB, 3 passes) turns the passphrase into a key, and XChaCha20-Poly1305 seals the file. The gateway then holds the whole decrypted map until Nessa quits or the gateway restarts.
- **Touch ID today.** The Mac app saves the passphrase itself in the login keychain and types it back after a fingerprint. That keeps the passphrase alive only to feed a key we could store directly.
- **Headless hosts.** \`nessa host add\` writes the passphrase next to the vault and passes it with \`--vault-passphrase-file\`. On those machines the passphrase protects nothing that file permissions don't.

## What changes

1. The machine holds the key. A random 256-bit key is sealed by the platform: the login keychain on macOS, DPAPI on Windows, the kernel keyring or a TPM on Linux.
2. A broker owns the secrets. Agents ask it to *use* a secret (sign a request, open a connection); they never read one.
3. The broker speaks [MCP](https://modelcontextprotocol.io), so a team can point Nessa at their own.

| Phase | What ships | Check |
| --- | --- | --- |
| 1 | Machine-held key, passphrase gone | TLA+ model of unlock |
| 2 | Broker process, read-free use | Stress step \`brokerUse\` |
| 3 | Sandboxed local chats | Escape attempt must fail |
| 4 | Bring your own broker | MCP conformance run |

## Open questions

- [ ] Does a headless Linux host without a TPM fall back to a file key, or refuse?
- [x] Keep Touch ID as the gate for opening the keychain item
- [ ] How long does the broker keep a used secret warm?
`

const planEdited = planMarkdown.replace(
  "On those machines the passphrase protects nothing that file permissions don't.",
  "On those machines the passphrase protects nothing that file permissions don't; where the host has a TPM, the broker reads a TPM-sealed key instead.",
)

const prototypeHtml = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Unlock flow prototype</title>
<style>
  :root { font-family: ui-sans-serif, system-ui, sans-serif; }
  body { margin: 0; min-height: 100vh; display: grid; place-items: center; color: var(--foreground, CanvasText); }
  .card { box-sizing: border-box; width: min(340px, 100%); padding: 28px; border-radius: 18px; border: 1px solid var(--border, ButtonBorder); }
  h1 { font-size: 17px; margin: 0 0 6px; font-weight: 600; }
  p { margin: 0 0 20px; font-size: 13px; line-height: 1.5; opacity: .7; }
  .steps { display: grid; gap: 10px; margin-bottom: 22px; }
  .step { display: flex; gap: 10px; align-items: center; font-size: 13px; }
  .dot { width: 18px; height: 18px; border-radius: 50%; border: 1.5px solid currentColor; opacity: .35; display: grid; place-items: center; font-size: 10px; }
  .step[data-done] .dot { opacity: 1; background: #2f7d4f; border-color: #2f7d4f; color: white; }
  button { width: 100%; height: 36px; border-radius: 10px; border: 0; background: var(--foreground, CanvasText); color: var(--background, Canvas); font: inherit; font-size: 13px; cursor: pointer; transition: transform 160ms ease-out; }
  button:active { transform: scale(0.97); }
</style>
</head>
<body>
  <div class="card">
    <h1>Open Nessa</h1>
    <p>Your secrets stay with this Mac. Touch ID unlocks them; nobody types a passphrase.</p>
    <div class="steps">
      <div class="step" data-done><span class="dot">✓</span>Key sealed by the keychain</div>
      <div class="step" id="s2"><span class="dot"></span>Broker started</div>
      <div class="step" id="s3"><span class="dot"></span>Agents can use secrets</div>
    </div>
    <button id="go">Unlock with Touch ID</button>
  </div>
  <script>
    const go = document.getElementById("go")
    go.addEventListener("click", () => {
      go.textContent = "Unlocking…"
      setTimeout(() => { document.getElementById("s2").setAttribute("data-done", ""); document.getElementById("s2").firstChild.textContent = "✓" }, 400)
      setTimeout(() => { document.getElementById("s3").setAttribute("data-done", ""); document.getElementById("s3").firstChild.textContent = "✓"; go.textContent = "Unlocked" }, 900)
    })
  </script>
</body>
</html>
`

function artifact(
  artifactId: string,
  name: string,
  mimeType: string,
  body: string,
): FilePart {
  return {
    kind: "file",
    artifactId,
    version: 1,
    name,
    digest: sampleArtifactDigest(artifactId, 1),
    mediaType: mimeType,
    size: new TextEncoder().encode(body).byteLength,
  }
}

export function sampleArtifactDigest(artifactId: string, version: number): string {
  return `sha256:sample-${artifactId}-v${version}`
}

const plan = artifact(
  "5ec1e7a0a1b2c3d4e5f60718293a4b5c",
  "nessa-secrets-without-a-passphrase.md",
  "text/markdown",
  planMarkdown,
)
export const samplePageArtifact = "c0ffee00a1b2c3d4e5f60718293a4b5c"
const prototype = artifact(
  samplePageArtifact,
  "unlock-flow.html",
  "text/html",
  prototypeHtml,
)

const sketchSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="320" viewBox="0 0 480 320">
  <rect width="480" height="320" rx="24" fill="#1f2937"/>
  <rect x="140" y="56" width="200" height="208" rx="20" fill="#111827" stroke="#374151" stroke-width="2"/>
  <circle cx="240" cy="132" r="34" fill="none" stroke="#f9fafb" stroke-width="6"/>
  <path d="M240 166v20" stroke="#f9fafb" stroke-width="6" stroke-linecap="round"/>
  <rect x="176" y="212" width="128" height="28" rx="14" fill="#2563eb"/>
</svg>
`

const sketch = artifact(
  "5ce7c400a1b2c3d4e5f60718293a4b5c",
  "unlock-sketch.svg",
  "image/svg+xml",
  sketchSvg,
)

const issuesDashboard = artifact(
  "da5b0a7da1b2c3d4e5f60718293a4b5c",
  "nessa-agent-issues.dashboard.json",
  "application/vnd.nessa.dashboard+json",
  issuesDashboardJson,
)

const failingChecks = artifact(
  "1a7e57190a1b2c3d4e5f60718293a4b5",
  "failing-checks.investigation.json",
  "application/vnd.nessa.investigation+json",
  failingChecksJson,
)

const hour = 3_600_000

function own(
  kind: SeededListing["kind"],
  channelId: string,
  chatTitle: string,
  agoMs: number,
): SeededListing {
  return { kind, reach: "own", publisher: "agent", agoMs, channelId, chatTitle }
}

function listedDoc(
  sessionId: string,
  artifactId: string,
  name: string,
  heading: string,
  listed: SeededListing,
): SeededArtifact {
  const body = `# ${heading}\n\n${listed.chatTitle ?? heading}, written up.\n`
  const mimeType =
    listed.kind === "page"
      ? "text/html"
      : listed.kind === "spreadsheet"
        ? "text/csv"
        : "text/markdown"
  const text =
    listed.kind === "page"
      ? `<!doctype html><title>${heading}</title><h1>${heading}</h1>`
      : listed.kind === "spreadsheet"
        ? "name,oklab\nsky,0.82 -0.03 -0.08\n"
        : body
  return {
    sessionId,
    file: artifact(artifactId, name, mimeType, text),
    text,
    listed,
    comments: [],
  }
}

const sampleLibrarySeeds: readonly SeededArtifact[] = [
  listedDoc(
    "page-mode",
    "11a0000000000000000000000000adr1",
    "adr-and-spec-research.md",
    "ADR and spec research",
    own("document", "desktop-app", "Composer page mode threshold", 4 * 60_000),
  ),
  listedDoc(
    "frost",
    "11a0000000000000000000000000stu1",
    "cells-study-sheet.md",
    "Cells study sheet",
    {
      kind: "document",
      reach: "own",
      publisher: "person",
      app: "student-workspace",
      agoMs: 40 * 60_000,
      chatTitle: "Cells study sheet",
    },
  ),
  listedDoc(
    "split-panes",
    "11a0000000000000000000000000pan1",
    "pane-layout-notes.md",
    "Pane layout notes",
    own("document", "desktop-app", "Split panes for the chat workspace", hour),
  ),
  listedDoc(
    "reconnect-storm",
    "11a0000000000000000000000000sto1",
    "reconnect-storm-report.md",
    "Reconnect storm report",
    own("document", "gateway", "Reconnect storm after sleep", 16 * hour),
  ),
  listedDoc(
    "tint",
    "11a0000000000000000000000000tin1",
    "window-tint-palette.csv",
    "Window tint palette",
    {
      ...own("spreadsheet", "desktop-app", "Tint the window from a picture", 26 * hour),
      openedAgoMs: 2 * hour,
    },
  ),
  listedDoc(
    "rate-limit",
    "11a0000000000000000000000000rat1",
    "rate-limit-headers-plan.md",
    "Rate limit headers plan",
    own("document", "gateway", "Rate limit headers", 30 * hour),
  ),
  listedDoc(
    "status-page-shared",
    "11a0000000000000000000000000sta1",
    "gateway-status-page.html",
    "Gateway status page",
    {
      kind: "page",
      reach: "share",
      publisher: "agent",
      agoMs: 60 * hour,
      chatTitle: "Status page for the team gateway",
    },
  ),
  listedDoc(
    "session-docs",
    "11a0000000000000000000000000sdk1",
    "sdk-lifecycle-guide.md",
    "SDK lifecycle guide",
    {
      ...own("document", "sdk", "Document session lifecycle", 70 * hour),
      openedAgoMs: 20 * hour,
    },
  ),
  listedDoc(
    "detect-opencode",
    "11a0000000000000000000000000onb1",
    "onboarding-flow.html",
    "Onboarding flow",
    own("page", "onboarding", "Detect OpenCode on PATH", 96 * hour),
  ),
  listedDoc(
    "intro-sound",
    "11a0000000000000000000000000snd1",
    "intro-sound-decision.md",
    "Intro sound decision",
    own("document", "onboarding", "Intro sound volume", 98 * hour),
  ),
  listedDoc(
    "release-notes",
    "11a0000000000000000000000000rel1",
    "release-notes-0-9.md",
    "Release notes 0.9",
    own("document", "release", "Draft 0.9 release notes", 140 * hour),
  ),
  listedDoc(
    "signing",
    "11a0000000000000000000000000sig1",
    "signing-on-ci-checklist.md",
    "Signing on CI checklist",
    own("document", "desktop-app", "Release build signing fails on CI", 170 * hour),
  ),
  listedDoc(
    "crdt",
    "11a0000000000000000000000000rdg1",
    "reading-notes-week-49.md",
    "Reading notes, week 49",
    own("document", "reading-list", "Summarise the CRDT paper", 220 * hour),
  ),
]

export const sampleArtifactSeeds: readonly SeededArtifact[] = [
  ...sampleLibrarySeeds,
  {
    sessionId: "issues-dashboard",
    file: issuesDashboard,
    text: issuesDashboardJson,
    listed: own(
      "dashboard",
      "desktop-app",
      "Dashboard of open and closed issues",
      9 * 60_000,
    ),
    comments: [],
  },
  {
    sessionId: "failing-checks",
    file: failingChecks,
    text: failingChecksJson,
    listed: own(
      "investigation",
      "desktop-app",
      "Why three checks fail on main",
      20 * 60_000,
    ),
    comments: [],
  },
  {
    sessionId: "vault-passphrase",
    file: plan,
    text: planMarkdown,
    listed: own(
      "document",
      "desktop-app",
      "Remove the vault passphrase prompt",
      2 * hour,
    ),
    comments: [
      {
        quote: "Headless hosts.",
        text: "Could the broker read a TPM-sealed key here instead of the file?",
        by: "person",
        replies: [
          "Yes, where the host has a TPM. Without one it stays a file key, and the plan says so under Open questions.",
        ],
      },
      {
        quote: "How long does the broker keep a used secret warm?",
        text: "Pick a number here so phase 2 can start.",
        by: "person",
        replies: [],
      },
    ],
    edits: [{ text: planEdited, forComment: 0 }],
  },
  {
    sessionId: "vault-passphrase",
    file: sketch,
    text: sketchSvg,
    comments: [],
  },
  {
    sessionId: "vault-passphrase",
    file: prototype,
    text: prototypeHtml,
    listed: own(
      "page",
      "desktop-app",
      "Remove the vault passphrase prompt",
      2 * hour + 60_000,
    ),
    comments: [],
  },
]

export const dashboardSample: SampleSession = {
  id: "issues-dashboard",
  channelId: "desktop-app",
  title: "Dashboard of open and closed issues",
  model: models.opus,
  status: "idle",
  updated: 1,
  started: 12,
  preview: "Every number on it opens where it came from.",
  runtime: {
    workspace: "/Users/sam/code/nessa-agent",
    modelName: "Claude Opus 5",
    contextWindowTokens: 1_000_000,
  },
  lease: { state: "live", environment: "here" },
  published: [issuesDashboard],
  messages: [
    [
      "user",
      12,
      [
        text(
          "Make me a dashboard of our issues: how many are closed, how fast we close them, and which labels pile up. I want to check every number.",
        ),
      ],
    ],
    [
      "agent",
      9,
      [
        read("issues.json"),
        text(
          "Here it is. Every tile, chart and table is worked out from the one issues file, so they can never disagree. Click any number to see its formula, the file it read and the rows it counted:",
        ),
        issuesDashboard,
      ],
    ],
  ],
}

export const investigationSample: SampleSession = {
  id: "failing-checks",
  channelId: "desktop-app",
  title: "Why three checks fail on main",
  model: models.opus,
  status: "idle",
  updated: 20,
  started: 45,
  preview: "The made-up projects lack a field that is now required.",
  runtime: {
    workspace: "/Users/sam/code/nessa-agent",
    modelName: "Claude Opus 5",
    contextWindowTokens: 1_000_000,
  },
  lease: { state: "live", environment: "here" },
  published: [failingChecks],
  messages: [
    [
      "user",
      45,
      [text("Three checks fail on main since this morning. Can you find out why?")],
    ],
    [
      "agent",
      20,
      [
        read("logs/place-a-project.log"),
        text(
          "The made-up projects in three checks lack a field that is now required. I tried it in a copy of the code, and with the field added all three pass.",
        ),
        failingChecks,
      ],
    ],
  ],
}

export const artifactsSample: SampleSession = {
  id: "vault-passphrase",
  channelId: "desktop-app",
  title: "Remove the vault passphrase prompt",
  model: models.opus,
  status: "idle",
  updated: 3,
  started: 40,
  preview: "The sandbox is now part of the plan, which has four phases.",
  pinned: true,
  runtime: {
    workspace: "/Users/sam/code/nessa-agent",
    modelName: "Claude Opus 5",
    contextWindowTokens: 1_000_000,
  },
  lease: { state: "live", environment: "here" },
  published: [plan, prototype, sketch],
  messages: [
    [
      "user",
      40,
      [
        text(
          "People keep typing the vault passphrase on every launch. Write up how we get rid of it, and sketch the unlock screen.",
        ),
      ],
    ],
    [
      "agent",
      32,
      [
        read("crates/nessa-vault/src/lib.rs"),
        read("crates/nessa-vault/src/application/named_secret.rs"),
        text(
          "The passphrase only exists to derive the vault key, so the machine can hold that key instead. I wrote the plan up as a doc:",
        ),
        plan,
        text("And a quick prototype of the unlock screen, so you can feel the flow:"),
        prototype,
        text("Here is the screen as a sketch:"),
        sketch,
      ],
    ],
    [
      "user",
      20,
      [text("Could the broker read a TPM-sealed key here instead of the file?")],
      {
        artifact: {
          artifactId: plan.artifactId,
          version: 1,
          commentId: `${plan.artifactId}-c0`,
        },
        threadAsk: { executions: [sampleAgentExecution], working: false },
      },
    ],
    [
      "agent",
      18,
      [
        text(
          "Added the TPM-sealed key to Headless hosts and answered in the thread. The unlock screen waits for [the **split panes** work](nessa://session/split-panes), so I left it out here.",
        ),
      ],
    ],
    ["user", 6, [text("Sounds good, let's plan the sandbox in too.")]],
    [
      "agent",
      3,
      [
        text(
          "The sandbox is now phase 3 of the plan: chats can write only to the project folder and their own home, and a stress step tries to escape and must fail. Phases 2 to 4 can run side by side once phase 1's model is reviewed.",
        ),
        plan,
      ],
    ],
    [
      "user",
      1,
      [text("Pick a number here so phase 2 can start.")],
      {
        artifact: {
          artifactId: plan.artifactId,
          version: 2,
          commentId: `${plan.artifactId}-c1`,
        },
        threadAsk: { executions: ["sample-agent-working"], working: true },
      },
    ],
  ],
}
