import type {
  ScorecardOverview,
  ScorecardRule,
  Steer,
  SteerKind,
} from "../../model/scorecard"

export const sampleNow = Date.UTC(2026, 11, 30, 20)
const day = 86_400_000

export const finished: ScorecardOverview = {
  standing: { state: "ready", isPushed: false, stillFailing: null },
  tests: { state: "passed", command: "pnpm test pane-layout" },
  changes: { additions: 58, deletions: 13 },
  rules: { corrected: 1 },
  steers: 2,
  toolCalls: 10,
  costMicros: 840_000,
  time: {
    totalMs: 266_000,
    waitedOnYouMs: 88_000,
    longestWait: { ms: 45_000, on: "pnpm test" },
  },
}

export const needsOk: ScorecardOverview = {
  ...finished,
  standing: { state: "needs_ok", tool: "pnpm test" },
  tests: { state: "not_run" },
  rules: { corrected: 0 },
}

export const stuck: ScorecardOverview = {
  ...finished,
  standing: { state: "stuck", failedTimes: 3 },
  tests: { state: "failing", command: "pnpm test pane-layout" },
}

export const veryLong: ScorecardOverview = {
  ...finished,
  standing: { state: "ready", isPushed: false, stillFailing: "pnpm lint" },
  tests: {
    state: "failing",
    command:
      "pnpm --filter @nessa/desktop exec vitest run src/desktop/workspace/ui/panes/pane-layout.test.tsx",
  },
  changes: { additions: 4182, deletions: 1377 },
  toolCalls: 1270,
  costMicros: 38_200_000,
  time: {
    totalMs: 19_440_000,
    waitedOnYouMs: 4_320_000,
    longestWait: { ms: 504_000, on: "pnpm build" },
  },
}

const spot = (turn: number, call?: number) => ({
  turnId: `turn-${turn}`,
  ...(call ? { toolCallId: `call-${turn}-${call}` } : {}),
})

export const sampleRules: readonly ScorecardRule[] = [
  {
    id: "tokens",
    rev: 2,
    text: "Use the theme tokens, never a hex colour.",
    state: "corrected",
    uses: [
      {
        id: "tokens-3",
        turn: 3,
        note: "Used a hex colour, until you corrected it",
        spot: spot(3, 1),
      },
    ],
  },
  {
    id: "shares",
    rev: 1,
    text: "Pane sizes are shares of the window, never pixels.",
    state: "followed",
    uses: [
      { id: "shares-1", turn: 1, note: "Kept each pane as a fraction", spot: spot(1) },
      { id: "shares-2", turn: 2, note: "Four panes still split by share", spot: spot(2) },
    ],
  },
  {
    id: "tests",
    rev: 1,
    text: "Run the tests for the files you changed before you finish.",
    state: "followed",
    uses: [
      { id: "tests-3", turn: 3, note: "Ran the pane-layout tests", spot: spot(3, 5) },
    ],
  },
  {
    id: "dependency",
    rev: 1,
    text: "Ask before adding a dependency.",
    state: "not_used",
    uses: [],
  },
]

export interface SampleSteer extends Steer {
  readonly project: "here" | "elsewhere"
  readonly isThisChat: boolean
}

const steer = (
  id: string,
  kind: SteerKind,
  daysAgo: number,
  chatTitle: string,
  words: string | null,
  before: string,
  target: string,
  after: string,
  rest: Partial<SampleSteer> = {},
): SampleSteer => ({
  id,
  kind,
  words,
  atMs: sampleNow - daysAgo * day,
  sentAtMs: null,
  chatTitle,
  before,
  target,
  after,
  project: "here",
  isThisChat: false,
  ...rest,
})

const thisChat = "Split panes for the chat workspace"
const sidebar = "Frosted sidebar loses blur mid-slide"
const drag = "Drag a chat to a new window"

export const sampleSteers: readonly SampleSteer[] = [
  steer(
    "not-yet",
    "refused",
    0,
    thisChat,
    "Not yet, I want to look at it first.",
    "Asked to push the branch",
    "git push",
    "Stopped and waited",
    { isThisChat: true },
  ),
  steer(
    "token",
    "steered",
    0,
    thisChat,
    "Use the theme token there, not a hex colour.",
    "Set the pane edge to a hex colour",
    "workspace-panes.css",
    "Changed it to the edge token",
    { isThisChat: true },
  ),
  steer(
    "slide",
    "stopped",
    1,
    sidebar,
    "Don’t fade it. Slide it.",
    "Added an opacity transition to the sidebar",
    "sidebar.css",
    "Removed the fade and slid it instead",
  ),
  steer(
    "header",
    "steered",
    2,
    "Rate limit headers",
    "Keep the old header too, clients read it.",
    "Renamed the header",
    "headers.rs",
    "Sends both",
    { project: "elsewhere" },
  ),
  steer(
    "undid",
    "undone",
    3,
    "Composer page mode threshold",
    null,
    "Rewrote the height check",
    "composer.tsx",
    "You sent a smaller change",
  ),
  steer(
    "tokens-please",
    "steered",
    9,
    drag,
    "Tokens please.",
    "Set the drop outline to a hex colour",
    "drop-target.css",
    "Used the accent token",
    { sentAtMs: sampleNow - 7 * day },
  ),
]
