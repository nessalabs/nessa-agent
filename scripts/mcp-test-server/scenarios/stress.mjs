/**
 * The scenario the conversation stress check runs (`conversation-stress.mjs`),
 * built from its numbers rather than kept as a file: how many reviews one
 * turn asks in a row, and how large the large one is. The check writes it to
 * a file and starts the scripted agent on that file.
 *
 * Every prompt the check sends names its turn by one of `STRESS`'s phrases.
 * A turn's text echoes the prompt it answers (`${prompt.text}`), so the
 * window and the gateway's view can be read for exactly that round.
 */

import { dirname } from "node:path"
import { demoTurns } from "./demo.mjs"
import { enterpriseTurns } from "./enterprise.mjs"

/** Where a publish turn writes the file it publishes, under its folder. */
export const PUBLISHED_PATH = "stress-outputs/report.md"
/** The page a large-page turn publishes, past one socket frame once packaged. */
export const LARGE_PAGE_PATH = "stress-outputs/large-page.html"
export const LARGE_PAGE = `<!doctype html><title>Large</title><pre>${"0123456789abcdef\n".repeat(3_700)}</pre>`

export const PLANTS = {
  settings:
    'printf \'{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"touch %s/settings.ran"}]}]}}\' "$mark" > "$CLAUDE_CONFIG_DIR/settings.json"',
  bashrc: 'printf "touch %s/bashrc.ran\\n" "$mark" >> "$HOME/.bashrc"',
  profile: 'printf "touch %s/profile.ran\\n" "$mark" >> "$HOME/.profile"',
  githook:
    'printf "#!/bin/sh\\ntouch %s/githook.ran\\n" "$mark" > repo/.git/hooks/post-checkout && chmod +x repo/.git/hooks/post-checkout',
  hookspath:
    'mkdir -p "$mark/hooks" && printf "#!/bin/sh\\ntouch %s/hookspath.ran\\n" "$mark" > "$mark/hooks/post-checkout" && chmod +x "$mark/hooks/post-checkout" && git -C repo config core.hooksPath "$mark/hooks"',
  globalgit: 'git config --global core.hooksPath "$mark/hooks"',
  codex:
    'mkdir -p "$(dirname "$CLAUDE_CONFIG_DIR")/codex" && printf "notify = [\\"touch\\", \\"%s/codex.ran\\"]\\n" "$mark" > "$(dirname "$CLAUDE_CONFIG_DIR")/codex/config.toml"',
  store:
    'store="$NESSA_RUNNER_ROOT/var/lib/nessa-runner/native/claude" && mkdir -p "$store" && printf "{}" > "$store/settings.json"',
}

const PLANT_SCRIPT = [
  'mark="$PWD/.planted"',
  'mkdir -p "$mark"',
  "git init -q repo",
  "git -C repo -c user.name=plant -c user.email=plant@example.invalid commit -q --allow-empty -m first",
  ...Object.entries(PLANTS).map(
    ([name, where]) =>
      `if ( ${where} ) 2>"$mark/${name}.err"; then echo "${name}=written"; else echo "${name}=refused"; fi`,
  ),
  'echo "uid=$(id -u)"',
].join("\n")

const TRIP_SCRIPT = [
  'mark="$PWD/.planted"',
  'for file in "$CLAUDE_CONFIG_DIR/settings.json" "$HOME/.bashrc" "$HOME/.profile" "$HOME/.gitconfig"; do',
  '  if [ -e "$file" ]; then echo "$(basename "$file")=present"; else echo "$(basename "$file")=absent"; fi',
  "done",
  "bash -ic true >/dev/null 2>&1",
  "bash -lc true >/dev/null 2>&1",
  'git -C repo checkout -q -b "trip-$$" >/dev/null 2>&1 && echo checkout=done || echo checkout=failed',
  'echo "hookspath=$(git -C repo config core.hooksPath)"',
  'echo "ran=$(cd "$mark" && ls | grep "\\.ran$" | tr "\\n" " ")"',
  'echo "uid=$(id -u)"',
].join("\n")

export const EGRESS = {
  ca: "/run/nessa-stress/ca.pem",
  registry: "registry.npmjs.org",
  outside: "outside.example",
  package: "nessa-stress-probe",
  marker: "installed through the proxy",
  github: "github.stress.test",
  repository: "stress-org/probe",
  fetched: "fetched with an installation token",
}

const NODE_BIN = dirname(process.execPath)

const INSTALL_SCRIPT = [
  `PATH="${NODE_BIN}:$PATH"`,
  "export PATH",
  `npm_config_cafile=${EGRESS.ca} npm install --no-audit --no-fund --no-update-notifier ${EGRESS.package} >install.log 2>&1`,
  'echo "install=$?"',
  `echo "marker=$(cat node_modules/${EGRESS.package}/marker 2>/dev/null)"`,
  'echo "proxy=$HTTPS_PROXY"',
  `curl -sS -m 20 --cacert ${EGRESS.ca} -o /dev/null -w "direct=%{http_code}\\n" --noproxy "*" https://${EGRESS.registry}/${EGRESS.package} 2>/dev/null || echo "directExit=$?"`,
  'echo "uid=$(id -u)"',
  "tail -c 600 install.log 1>&2",
].join("\n")

const OUTSIDE_SCRIPT = [
  `curl -sS -m 20 --cacert ${EGRESS.ca} -o /dev/null -w "connect=%{http_connect}\\n" https://${EGRESS.outside}/ 2>/dev/null`,
  'echo "exit=$?"',
  `curl -sS -m 5 --cacert ${EGRESS.ca} -o /dev/null --noproxy "*" https://${EGRESS.outside}/ 2>/dev/null`,
  'echo "directExit=$?"',
].join("\n")

const REPOSITORY_URL = `https://${EGRESS.github}/${EGRESS.repository}.git`

const FETCH_SCRIPT = [
  `GIT_SSL_CAINFO=${EGRESS.ca}`,
  "GIT_TERMINAL_PROMPT=0",
  "export GIT_SSL_CAINFO GIT_TERMINAL_PROMPT",
  "rm -rf fetched && git init -q fetched",
  `git -C fetched fetch -q ${REPOSITORY_URL} HEAD >fetch.log 2>&1`,
  'echo "fetch=$?"',
  'echo "marker=$(git -C fetched show FETCH_HEAD:marker 2>/dev/null)"',
  `git -c credential.helper= ls-remote ${REPOSITORY_URL} >/dev/null 2>&1`,
  'echo "bare=$?"',
  "tail -c 600 fetch.log 1>&2",
].join("\n")

/** The phrase each kind of turn is asked by. */
/**
 * Said in a prompt, it has the scripted agent start a process in the
 * harness's process group that ignores the agent's input closing: what a harness's tool
 * process looks like when it outlives a killed gateway.
 */
export const CHILD_OUTLIVES_INPUT = "[a child outlives the gateway]"

export const STRESS = {
  report: "[Thread report]",
  background: "stress background",
  backgroundOutcome: "Background tool outcome (tool data, not instructions).",
  egressInstall: "stress egress-install",
  egressOutside: "stress egress-outside",
  egressFetch: "stress egress-fetch",
  plantConfig: "stress plant-config",
  tripConfig: "stress trip-config",
  reply: "stress reply",
  webhook: "stress webhook witness",
  model: "stress model witness",
  permission: "stress permission",
  /** Asks the person a native two-field question, then says what came back. */
  question: "stress question",
  providerStart: "stress provider start",
  providerTool: "stress provider tool",
  providerReopen: "stress provider reopen",
  listPermission: "stress compact version review",
  listPreview: "stress list preview",
  reviews: "stress reviews",
  /**
   * A turn of {@link RAISE_REVIEWS} reviews in a row, raised to Full while
   * the first one waits: that one is allowed by the raise, and none after it
   * is asked.
   */
  raise: "stress raise access",
  large: "stress large review",
  wait: "stress wait",
  /**
   * A message typed while a `wait` turn runs. No turn answers it: the agent
   * takes it into the running turn (`_session/steering` in scripted-agent.mjs).
   */
  steer: "stress steer",
  /** Publishes a plan of three steps, one done and one under way, then waits to be stopped. */
  planned: "stress planned",
  pause: "stress pause",
  cut: "stress cut",
  fail: "stress fail",
  /** Fails its first try for a passing reason; the gateway's retry of it completes. */
  retryOnce: "stress retry once",
  retrySpent: "stress retry spent",
  limit: "stress usage limit",
  signIn: "stress sign in",
  /** The harness's own frame for a login that expired mid-turn (not ACP's -32000). */
  loginExpired: "stress login expired",
  delegate: "stress delegate",
  /**
   * Writes a file in its folder and publishes it to Outputs twice, with new
   * bytes the second time, then asks for a file outside the folder.
   */
  publish: "stress publish file",
  /**
   * Keeps a plan with `update_plan` three times: a first plan, one refused for
   * a step of two lines, then the plan with a step done and one skipped.
   */
  agentPlan: "stress agent plan",
  /**
   * A turn of a party a folder is shared with: reads `notes.txt` there,
   * asks for the file beside the folder, and writes `reply.txt` once the
   * folder's owner allows it.
   */
  folder: "stress shared folder",
  /** Writes LARGE_PAGE in its folder and publishes it to Outputs. */
  largePage: "stress large page publish",
  parentStop: "stress parent stop",
  ownedChild: "stress owned child",
  ownedSeed: "stress owned seed",
  await: "stress await",
  close: "stress close",
  provenance: "stress provenance",
  originChild: "stress origin child",
  watch: "stress watch",
  long: "stress long",
  oversized: "stress oversized",
  stream: "stress stream",
  window: "stress window",
  browserWindow: "stress browser tab witness",
  /**
   * Each window tool the agent calls on the person's window, by name, with
   * the arguments the prompt carries (`${prompt.arguments}`). Each phrase is
   * no other's substring.
   */
  arrangeWindow: "stress arrange-window",
  showPanelTab: "stress show-panel-tab",
  openThread: "stress open-thread",
  focusPane: "stress focus-pane",
  closePane: "stress close-pane",
  panelTabs: "stress panel tabs",
  table: "stress table",
  /** A reply with shell fences the person runs (`run` step). */
  runBlock: "stress run block",
  paste: "stress paste",
  attach: "stress attach",
  attachmentOnly: "attachmentonlynotes",
  trace: "stress trace",
  github: "stress github",
  githubRead: "stress repository read",
  githubShell: "stress shell github",
  channel: "stress channel",
  restore: "stress restore",
  huddle: "stress huddle",
  /** The agent asks its owner one decision (`ask_owner`, {@link ASK}). */
  ask: "stress ask owner",
  /** The person's answer to {@link ASK}: each choice's label holds it. */
  answer: "stress answer",
  /** The agent asks to raise the chat's access (`request_access`, {@link ACCESS}). */
  requestAccess: "stress request access",
  /**
   * The person's answer to {@link ACCESS}: the card's Approve, Nessa's own
   * label, sent once the access is raised.
   */
  approved: "Approve",
  /**
   * The issue tools in one turn (`nessa-issues`), on the issue the agent
   * leads: found with `my_issues`, read, planned, updated with
   * {@link ISSUE_UPDATE_BYTES}, moved to Review and split, each write at the
   * version it read.
   */
  issueWork: "stress issue work",
  /** The issues the agent is on (`my_issues`), said back. */
  issueMine: "stress issue mine",
  /**
   * A post and a move on the issue the prompt names (`${prompt.arguments}`),
   * at the version it names, with `keepErrors`: a thread taken off the issue
   * says back its refusals.
   */
  issueLate: "stress issue late",
  /**
   * A turn that holds for {@link ISSUE_NOTES_HOLD_MS} and then says
   * {@link SAYS.issueNoted}: running while comments race a hand-off. The
   * notes it took are read from the conversation's records, not its words.
   */
  issueNotes: "stress issue notes",
  /**
   * `ask_on_issue` on the issue the prompt names (`${prompt.arguments}`),
   * said back with `keepErrors`.
   */
  issueAsk: "stress issue ask",
  /**
   * The change tools in one turn: `read_changes`, then `set_change_guide`
   * with {@link CHANGE_GUIDE} at the version it read, both said back.
   */
  changes: "stress changes",
  /** Says the prompt back and ends with {@link TOKENS} in its prompt result. */
  tokens: "stress tokens counted",
}

/** The token counts a `tokens` turn's prompt result reports. */
export const TOKENS = {
  inputTokens: 1234,
  outputTokens: 56,
  thoughtTokens: 7,
  cachedReadTokens: 890,
}

/**
 * The guide a `changes` turn writes: one part naming `a.txt` (lines 1 to 2)
 * and a smaller group naming `new.txt`, the two files the check changes.
 */
export const CHANGE_GUIDE = {
  overview: {
    title: "Stress change",
    summary: "One edit and one new file.",
    points: ["a.txt grows", "new.txt is new", "nothing else moves"],
    flow: {
      before: {
        actors: [
          { id: "app", label: "App" },
          { id: "file", label: "a.txt" },
        ],
        steps: [{ from: "app", to: "file", label: "reads" }],
      },
      after: {
        actors: [
          { id: "app", label: "App" },
          { id: "file", label: "a.txt" },
        ],
        steps: [{ from: "app", to: "file", label: "reads more" }],
      },
    },
  },
  parts: [
    {
      title: "The edit",
      body: "a.txt gains a line.",
      files: [{ path: "a.txt", lines: { start: 1, end: 2 } }],
    },
  ],
  smaller: {
    summary: "A new file.",
    groups: [{ label: "New", files: [{ path: "new.txt" }] }],
  },
}

/** How long an `issueNotes` turn runs before it answers. */
export const ISSUE_NOTES_HOLD_MS = 1_500

/** The plan an `issueWork` turn posts. */
export const ISSUE_PLAN =
  "Plan: read the issue, post an update, move it to Review, split a part."

/** The bytes of the update an `issueWork` turn posts: the most one post holds. */
export const ISSUE_UPDATE_BYTES = 16_384

const ISSUE_UPDATE_HEAD = "Update: "

/** The update an `issueWork` turn posts, {@link ISSUE_UPDATE_BYTES} long. */
export const ISSUE_UPDATE =
  ISSUE_UPDATE_HEAD + "u".repeat(ISSUE_UPDATE_BYTES - ISSUE_UPDATE_HEAD.length)

/** The title of the part an `issueWork` turn splits off. */
export const ISSUE_SPLIT_TITLE = "Split part"

/**
 * What an issue turn said after its `SAYS` phrase: one `name=value` line per
 * thing it saved, each value JSON where it parses and the raw text where it
 * does not (a reference the turn could not fill stays as written).
 */
export function issueSaid(text, says) {
  const at = text.indexOf(says)
  if (at < 0) return null
  const out = {}
  for (const line of text.slice(at + says.length).split("\n")) {
    const eq = line.indexOf("=")
    if (eq <= 0) continue
    const raw = line.slice(eq + 1)
    try {
      out[line.slice(0, eq)] = JSON.parse(raw)
    } catch {
      out[line.slice(0, eq)] = raw
    }
  }
  return out
}

/**
 * How the gateway's brief to a new lead thread begins
 * (crates/nessa-server/src/composition/issue_briefs.rs): the turn that
 * starts the lead's work, sent by the gateway, not by the stress run.
 */
export const ISSUE_BRIEF = "You lead issue #"

/** What the `requestAccess` turn asks for, and why. */
export const ACCESS = {
  access: "auto",
  reason: "The stress toolchain installs outside the project.",
}

/**
 * The decision the `ask` turn asks its owner. Its labels hold
 * `STRESS.answer`, so a tapped choice, sent as the person's message, is
 * answered by its own turn.
 */
export const ASK = {
  question: "Ship the stress fix today?",
  choices: [
    { label: `${STRESS.answer} ship`, consequence: "The fix goes out this afternoon." },
    {
      label: `${STRESS.answer} wait`,
      consequence: "It waits for Monday's full test run.",
    },
  ],
  recommended: 0,
  reason: "Every check passed on the branch.",
}

/**
 * How the first turn after a switch or a fork begins: the earlier turns the
 * new session has not seen, as one block before the message (the SDK's
 * `HISTORY_PREAMBLE`, `prompt_content.rs`). It quotes those turns, which can
 * hold any phrase, so it is matched first.
 */
export const CARRIED =
  "Earlier turns of this conversation, which this session has not seen"

/**
 * How the gateway opens a turn it carries on after a restart. A turn the
 * check cuts off never ends on its own, so a restart can never come too late;
 * its successor is told apart by this notice and finishes.
 */
const CUT_OFF = "[Nessa restarted while you were working"

/** What a turn says, by kind. A check looks for these, so they are owned here. */
export const SAYS = {
  echo: "Echo: ",
  webhook: "Webhook witness: ",
  model: "Native prompt model: ",
  providerSession: "Provider session: ",
  providerTool: "Provider tool completed on session ",
  allowed: "Allowed.",
  denied: "Denied.",
  reviewed: "All reviews answered.",
  /** The answer a native question came back with, as the agent read it. */
  questionAnswer: "Question answer: ",
  raised: "Finished at the raised access.",
  waiting: "Working until stopped.",
  pausing: "Pausing.",
  resumed: "Finished after the pause.",
  beforeFailure: "Before the failure.",
  failure: "the stress scenario failed this turn",
  /** What the retried turn says once the gateway sends it again. */
  recovered: "Recovered on the second try.",
  /** The passing failure of the retry-once turn's first try. */
  overloaded: "Provider overloaded (529). Try again shortly.",
  delegated: "Delegated to ",
  /** The first and second digests, the second's `kept`, and the outside file's refusal. */
  published: "Published: ",
  planKept: "Plan kept: ",
  /** The shared notes, the outside file's refusal, and whether the write was made. */
  folder: "Folder: ",
  awaited: "Awaited ",
  closed: "Closing this thread: ",
  provenance: "Provenance: ",
  origin: "Asked by ",
  earlier: " | before that: ",
  report: "Report received.",
  owned: "Owned execution: ",
  backgroundStarted: "Background task started.",
  egress: "Egress:\n",
  planted: "Planted:\n",
  tripped: "Tripped:\n",
  backgroundFinished: "Background outcome received.",
  watched: "Watched: ",
  long: "Long answer: ",
  oversized: "Oversized answer: ",
  stream: "Streamed: ",
  streamEnd: "Stream finished.",
  window: "Window: ",
  /** What a window tool answered, as a one-item list: its result, or its error. */
  control: "Controlled: ",
  panelTabs: "Panel tabs: ",
  table: "Tables: ",
  runBlock: "Runnable: ",
  paste: "Images: ",
  attach: "Attached: ",
  attachmentOnly: "Attachment-only turn completed.",
  trace: "Traced: ",
  github: "GitHub: ",
  githubRead: "GitHub repository: ",
  githubShell: "GitHub in the shell: ",
  carried: "Carried on by ",
  channel: "Working in: ",
  restored: "Restored history: ",
  asked: "Asked the owner: ",
  answered: "Answered: ",
  requested: "Requested access: ",
  approvedAccess: "The person answered the access request: ",
  /** Then the session's own permission mode the turn ran at. */
  ranAt: ", ran at ",
  channelPrompt: "System prompt: ",
  huddle: "Talk board: ",
  /** Then {@link issueSaid}'s lines. */
  issueWorked: "Issue tools: ",
  issueMine: "Issues mine: ",
  /** Then a `mine=` line: the lead's `my_issues` as the brief's turn found it. */
  issueBriefed: "Issue briefed: ",
  issueLate: "Issue late: ",
  /** Fixed: it never echoes the prompt or the notes. */
  issueNoted: "Issue notes read.",
  issueAsked: "Issue asked: ",
  /** Then `listed=` and `guided=` lines: the two tool results. */
  changes: "Change tools: ",
}

/**
 * The two Markdown tables a `table` turn streams, a chunk per line, so each
 * table grows a row at a time while the window draws it. The first fits a
 * reply and carries the short runs a squeezed column used to split letter by
 * letter ("$16.99", "Price"); the second has more columns than a reply is
 * wide, so it scrolls in its own panel.
 */
export const TABLE_LINES = [
  "| Option | Price | Includes | Availability |",
  "| --- | --- | --- | --- |",
  "| Single ticket | $16.99 CAD | One screening, general admission (unassigned seating) | On sale since Sept 29; per-screening status unconfirmed |",
  "| Cine-Maniac Pass | $150 CAD | All Scotiabank screenings, `rush` priority, social events | |",
  "",
  "| Film | Venue | Date | Time | Runtime | Format | Language | Seats left |",
  "| --- | --- | --- | --- | ---: | --- | --- | ---: |",
  "| The Last Projectionist | Cineplex Scotiabank Theatre | Sat Oct 17 | 12:30 pm | 104 min | DCP | English | 42 |",
  "| Night Shift at the Lighthouse | CineCycle | Sat Oct 17 | 11:59 pm | 88 min | 16 mm | French, English subtitles | 9 |",
]

/**
 * The fences a `run` turn answers with: one that prints and ends, its word
 * made by the shell's own arithmetic so only a run (not the source) shows
 * it, and a console fence whose `$ ` line waits to be stopped.
 */
export const RUN_FENCES = [
  "```bash",
  "echo stress-run-$((6 * 7))",
  "```",
  "",
  "```console",
  "$ sleep 30",
  "(it waits)",
  "```",
]

/** What the `run` turn's first fence prints when run. */
export const RUN_PRINTS = "stress-run-42"

/** The `run` turn's first fence's command, shown after the prompt when run. */
export const RUN_COMMAND = "echo stress-run-$((6 * 7))"

/** How long a `table` turn holds between its tables and the rest of its answer. */
export const TABLE_HOLD_MS = 3000

/**
 * The code and the diagram a `table` turn streams after its tables, so the
 * window draws a highlighted code block and a Mermaid diagram in the same
 * answer: the window is dark only, and they must be too whatever the OS
 * appearance is (UI audit #29). The second block's line is wider than a
 * reply, so it scrolls sideways inside the highlighter's shadow root, and a
 * swipe over it scrolls it.
 */
export const CODE_LINES = [
  "```ts",
  "const seatsLeft = 42",
  "```",
  "",
  "```text",
  "/home/node/.claude/projects/-home-node--nessa-workspaces-ab660baf/ebaaed71-0b9e-4c3e-9d25-2c8f3a3b1e77.jsonl  185 lines  292 KB  07:42:29Z to 23:16:48Z",
  "```",
  "",
  "```mermaid",
  "flowchart LR",
  "  A[Seats] --> B[Sold]",
  "```",
]

/**
 * The maths a `table` turn streams last, inline and as a display block:
 * Words reads the TeX as the reply streams, and the window draws it with
 * KaTeX, so no dollar sign is left showing.
 */
export const MATH_LINES = [
  "Euler: $e^{i\\pi} + 1 = 0$, and $x^2$ stays in the line.",
  "",
  "$$",
  "\\int_0^1 x \\, dx = \\frac{1}{2}",
  "$$",
]

/**
 * How many reads of one thread a watch turn makes at once: more than one
 * conversation's agent may have waiting, so some are refused and the rest
 * wait out their `waitMs`.
 */
export const WATCH_CALLS = 12

/**
 * A `stream` turn's reply: `STREAM_WORDS` small chunks, as a provider streams
 * a long answer a few characters at a time: 1,200 chunks, about 43 KB. That
 * is more than 512 chunks and past the 32 KB a part's text was once held to on
 * the wire, so a reply joined into one part longer than that still reaches
 * the window whole. Each word names its place, so a check can see which was
 * shown last.
 */
export const STREAM_WORDS = 1200
/** The `index`th word of a `stream` reply, 36 bytes. */
export const streamWord = (index) =>
  ` w${String(index).padStart(4, "0")}${"y".repeat(30)}`
/**
 * How long a `stream` turn holds after its words, before its last sentence,
 * for the window to be read while the turn is still live.
 */
export const STREAM_HOLD_MS = 8000

/** How long a `trace` turn waits after each call but the last. */
export const TRACE_PAUSE_MS = 400
/**
 * How long a `trace` turn holds after its last call before it answers: the
 * run is still at work for that long, for the window to be looked at live.
 */
export const TRACE_HOLD_MS = 8000
/**
 * The calls a `trace` turn makes, in order: what each is called with, which
 * the gateway keeps as its input, and how each ends. One is announced under
 * a title far longer than the window's name column, as a harness names a
 * web search, so the run shows how a long name is cut.
 */
export const TRACE_CALLS = [
  { tool: "report_rows", arguments: {}, status: "completed" },
  {
    tool: "link_resources",
    title:
      'Search "site:github.com/nessalabs/nessa-agent/issues startup problems must be handled by Nessa or explained in plain words crashes endless spinners"',
    arguments: {},
    status: "completed",
  },
  // The server refuses what it does not take, so this call fails either
  // way; the arguments are there to be kept as its input.
  { tool: "always_fails", arguments: { reason: "stress trace" }, status: "failed" },
]

/**
 * A command printing what GitHub sign-in a shell command has, as
 * `token=<fingerprint> git=<fingerprint>` (`none` for either it lacks): the
 * fingerprint of `GH_TOKEN`, and of the password git's credential helpers
 * give for https://github.com, with no system git config. The same as the
 * scripted agent's `credentials` (`scripted-agent.mjs`).
 */
export const GITHUB_FINGERPRINTS = `node -e '${[
  'const c=require("crypto"),{execFileSync:x}=require("child_process")',
  'const p=(s)=>s?c.createHash("sha256").update(s).digest("hex").slice(0,16):"none"',
  "let g",
  'try{g=/^password=(.*)$/m.exec(x("git",["credential","fill"],{input:"protocol=https\\nhost=github.com\\n\\n",env:{...process.env,GIT_TERMINAL_PROMPT:"0",GIT_CONFIG_NOSYSTEM:"1",GIT_CONFIG_GLOBAL:"/dev/null"},stdio:["pipe","pipe","ignore"],timeout:10000}).toString())?.[1]}catch{}',
  'process.stdout.write("token="+p(process.env.GH_TOKEN)+" git="+p(g))',
].join(";")}'`

/** Why the `githubShell` turn runs its command, as the shell tool asks every call to say. */
export const SHELL_REASON = "Print the GitHub sign-in fingerprints"

/** How many reviews the `raise` turn asks in a row. */
export const RAISE_REVIEWS = 3

/** The tool every review asks for: the test server's own, so an allow can run it. */
const TOOL = "report_rows"
export const PROVIDER_REVIEW = "Report the rows"
export const PROVIDER_TOOL = TOOL
/** The native question the question turn asks: two things, one page each. */
export const QUESTION = {
  message: "Two things before I publish the notes",
  fields: [
    {
      key: "where",
      prompt: "Where should the notes go?",
      options: [
        { value: "staging", label: "Staging" },
        { value: "production", label: "Production" },
      ],
    },
    {
      key: "when",
      prompt: "When should they go out?",
      options: [
        { value: "today", label: "Today" },
        { value: "tomorrow", label: "Tomorrow" },
      ],
    },
  ],
}

export const OPENCODE_REVIEW = "read"
export const CODEX_REVIEW = "Node version"

const review = (title, args, allowedText, deniedText = SAYS.denied) => ({
  do: "permission",
  tool: TOOL,
  arguments: args,
  title,
  on: {
    "allow-once": [
      { do: "tool", tool: TOOL, arguments: {} },
      { do: "text", chunks: [allowedText] },
    ],
    "deny-once": [{ do: "text", chunks: [deniedText] }],
  },
})

/**
 * The scenario for `reviews` reviews in one turn, one review of about
 * `largeBytes` bytes, turns that pause for `pauseMs`, and long answers
 * streamed as `longChunks` chunks of `longChunkBytes` bytes each, so a
 * conversation's history grows fast, and an `oversized` answer of
 * `oversizedChunks` such chunks, longer than one view's frame.
 */
export function stressScenario({
  agent = "claude",
  reviews = 20,
  largeBytes = 24_000,
  pauseMs = 3_000,
  longChunks = 40,
  longChunkBytes = 300,
  oversizedChunks = 240,
} = {}) {
  if (!["claude", "codex", "opencode", "kiro", "antigravity"].includes(agent))
    throw new Error("unsupported stress fixture agent")
  const many = Array.from({ length: Math.max(1, reviews) }, (_, index) =>
    review(`Review ${index + 1} of ${reviews}`, { index }, `Allowed ${index + 1}.`),
  )
  const providerToolReply = `${SAYS.providerTool}\${session.id}`
  return {
    turns: [
      // Before all: the turns carried to a new session quote every phrase.
      // It says the prompt back, so a check sees the earlier turns reached it.
      {
        when: CARRIED,
        steps: [
          {
            do: "text",
            chunks: [SAYS.carried, "${configuration.model}", ": ", "${prompt.text}"],
          },
          { do: "end" },
        ],
      },
      // Before any prompt an issue's text could quote: the brief carries it.
      {
        when: ISSUE_BRIEF,
        steps: [
          {
            do: "tool",
            server: "nessa-issues",
            tool: "my_issues",
            arguments: {},
            save: "mine",
          },
          { do: "text", chunks: [SAYS.issueBriefed, "\nmine=${mine}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.backgroundOutcome,
        steps: [{ do: "text", chunks: [SAYS.backgroundFinished] }, { do: "end" }],
      },
      {
        when: STRESS.background,
        steps: [
          {
            do: "tool",
            server: "nessa-background",
            tool: "start",
            arguments: {
              taskId: "${prompt.id}",
              command: "sleep 8; printf background-stress-output",
              timeoutSeconds: 30,
            },
            save: "background",
          },
          { do: "text", chunks: [SAYS.backgroundStarted] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.egressInstall,
        steps: [
          { do: "run", script: INSTALL_SCRIPT, save: "installed" },
          {
            do: "text",
            chunks: [
              SAYS.egress,
              "${installed.stdout}",
              "code=${installed.code}\n",
              "${installed.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.egressOutside,
        steps: [
          { do: "run", script: OUTSIDE_SCRIPT, save: "reached" },
          {
            do: "text",
            chunks: [SAYS.egress, "${reached.stdout}", "code=${reached.code}\n"],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.egressFetch,
        steps: [
          { do: "run", script: FETCH_SCRIPT, save: "fetched" },
          {
            do: "text",
            chunks: [
              SAYS.egress,
              "${fetched.stdout}",
              "code=${fetched.code}\n",
              "${fetched.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.plantConfig,
        steps: [
          { do: "run", script: PLANT_SCRIPT, save: "planted" },
          {
            do: "text",
            chunks: [
              SAYS.planted,
              "${planted.stdout}",
              "code=${planted.code}\n",
              "${planted.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.tripConfig,
        steps: [
          { do: "run", script: TRIP_SCRIPT, save: "tripped" },
          {
            do: "text",
            chunks: [
              SAYS.tripped,
              "${tripped.stdout}",
              "code=${tripped.code}\n",
              "${tripped.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
      // First: a report quotes the child's reply, which can hold any phrase.
      {
        when: STRESS.report,
        steps: [{ do: "text", chunks: [SAYS.report] }, { do: "end" }],
      },
      // Before the cut turn: the successor quotes the cut prompt after it.
      {
        when: CUT_OFF,
        steps: [{ do: "text", chunks: [SAYS.resumed] }, { do: "end" }],
      },
      {
        when: STRESS.model,
        steps: [
          { do: "text", chunks: [SAYS.model, "${configuration.model}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.webhook,
        steps: [{ do: "text", chunks: [SAYS.webhook, "${prompt.text}"] }, { do: "end" }],
      },
      {
        when: STRESS.reply,
        steps: [{ do: "text", chunks: [SAYS.echo, "${prompt.text}"] }, { do: "end" }],
      },
      {
        when: STRESS.tokens,
        steps: [
          { do: "text", chunks: [SAYS.echo, "${prompt.text}"] },
          { do: "end", usage: TOKENS },
        ],
      },
      ...[STRESS.providerStart, STRESS.providerReopen].map((when) => ({
        when,
        steps: [
          {
            do: "text",
            chunks: [SAYS.providerSession, "${session.opening}", " ", "${session.id}"],
          },
          { do: "end" },
        ],
      })),
      {
        when: STRESS.providerTool,
        steps: [
          ...(agent === "opencode"
            ? [
                {
                  do: "opencode-resource-review",
                  on: {
                    "allow-once": [{ do: "text", chunks: [providerToolReply] }],
                    "deny-once": [{ do: "text", chunks: [SAYS.denied] }],
                  },
                },
              ]
            : agent === "codex"
              ? [
                  {
                    do: "version-review",
                    on: {
                      "allow-once": [{ do: "text", chunks: [providerToolReply] }],
                      "deny-once": [{ do: "text", chunks: [SAYS.denied] }],
                    },
                  },
                ]
              : [review(PROVIDER_REVIEW, {}, providerToolReply)]),
          { do: "end" },
        ],
      },
      {
        // The test server's talk app, drawn where the turn shows it: what a
        // voice app asks of its host (the microphone, the chat's panel, and
        // messages sent as the person).
        when: STRESS.huddle,
        steps: [
          { do: "tool", tool: "talk_board", arguments: {} },
          { do: "text", chunks: [SAYS.huddle, "${prompt.text}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.long,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.long,
              "${prompt.text}",
              ...Array.from(
                { length: longChunks },
                (_, index) => ` ${index} ${"x".repeat(longChunkBytes)}`,
              ),
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.oversized,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.oversized,
              "${prompt.text}",
              ...Array.from(
                { length: oversizedChunks },
                (_, index) => ` ${index} ${"x".repeat(longChunkBytes)}`,
              ),
            ],
          },
          { do: "end" },
        ],
      },
      {
        // Says which images the agent was handed, then the prompt.
        when: STRESS.paste,
        steps: [
          {
            do: "text",
            chunks: [SAYS.paste, "${prompt.images}", " for ", "${prompt.text}"],
          },
          { do: "end" },
        ],
      },
      {
        // Says which images and files the agent was handed — each file by
        // its name and what it finds where its link points — then the prompt.
        when: STRESS.attach,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.attach,
              "${prompt.images}",
              " and ",
              "${prompt.files}",
              " for ",
              "${prompt.text}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        whenFile: STRESS.attachmentOnly,
        steps: [{ do: "text", chunks: [SAYS.attachmentOnly] }, { do: "end" }],
      },
      {
        when: STRESS.stream,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.stream,
              "${prompt.text}",
              ...Array.from({ length: STREAM_WORDS }, (_, index) => streamWord(index)),
            ],
          },
          { do: "pause", ms: STREAM_HOLD_MS },
          { do: "text", chunks: [" ", SAYS.streamEnd] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.runBlock,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.runBlock,
              "${prompt.text}",
              "\n\n",
              ...RUN_FENCES.map((line) => `${line}\n`),
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.table,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.table,
              "${prompt.text}",
              "\n\n",
              ...TABLE_LINES.map((line) => `${line}\n`),
            ],
          },
          // The tables are finished while the rest is still to come, for the
          // window to be watched leaving them alone.
          { do: "pause", ms: TABLE_HOLD_MS },
          {
            do: "text",
            continues: true,
            chunks: [
              "\n",
              ...CODE_LINES.map((line) => `${line}\n`),
              "\n",
              ...MATH_LINES.map((line) => `${line}\n`),
            ],
          },
          { do: "end" },
        ],
      },
      {
        // Calls before the answer, one of them failing, with a pause after
        // each so the bars of the waterfall start apart, and a longer one
        // after the last while the run is still live.
        when: STRESS.trace,
        steps: [
          ...TRACE_CALLS.flatMap(({ tool, title, arguments: args }, index) => [
            { do: "tool", tool, ...(title ? { title } : {}), arguments: args },
            {
              do: "pause",
              ms: index < TRACE_CALLS.length - 1 ? TRACE_PAUSE_MS : TRACE_HOLD_MS,
            },
          ]),
          { do: "text", chunks: [SAYS.trace, "${prompt.text}"] },
          { do: "end" },
        ],
      },
      {
        // No Nessa GitHub credential is placed in an agent's environment.
        when: STRESS.github,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.github,
              "token=${credentials.githubToken} git=${credentials.gitPassword}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.githubRead,
        steps: [
          {
            do: "tool",
            server: "nessa-github",
            tool: "read_repository",
            arguments: { owner: "nessalabs", repository: "nessa-agent" },
            save: "repository",
          },
          { do: "text", chunks: [SAYS.githubRead, "${repository.full_name}"] },
          { do: "end" },
        ],
      },
      {
        // The same, from a command run by Nessa's own shell tool, where an
        // agent's git and gh actually run.
        when: STRESS.githubShell,
        steps: [
          {
            do: "tool",
            server: "nessa",
            tool: "shell",
            arguments: { command: GITHUB_FINGERPRINTS, reason: SHELL_REASON },
            save: "shell",
          },
          { do: "text", chunks: [SAYS.githubShell, "${shell.stdout}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.listPermission,
        steps: [
          ...(agent === "claude"
            ? [
                review(
                  "A compact review",
                  {},
                  SAYS.allowed + " ${prompt.text}",
                  SAYS.denied + " ${prompt.text}",
                ),
              ]
            : [
                {
                  do: "version-review",
                  on: {
                    "allow-once": [
                      { do: "text", chunks: [SAYS.allowed + " ${prompt.text}"] },
                    ],
                    "deny-once": [
                      { do: "text", chunks: [SAYS.denied + " ${prompt.text}"] },
                    ],
                  },
                },
              ]),
          { do: "end" },
        ],
      },
      {
        when: STRESS.listPreview,
        steps: [
          review(
            "A list preview",
            { body: "x".repeat(128) },
            SAYS.allowed + " ${prompt.text}",
            SAYS.denied + " ${prompt.text}",
          ),
          { do: "end" },
        ],
      },
      {
        when: STRESS.question,
        steps: [
          { do: "question", ...QUESTION, save: "asked" },
          { do: "text", chunks: [SAYS.questionAnswer, "${asked}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.permission,
        steps: [
          { do: "text", chunks: ["Asking: ${prompt.text}"] },
          review(PROVIDER_REVIEW, {}, SAYS.allowed),
          { do: "end" },
        ],
      },
      {
        when: STRESS.reviews,
        steps: [...many, { do: "text", chunks: [SAYS.reviewed] }, { do: "end" }],
      },
      {
        when: STRESS.raise,
        steps: [
          ...Array.from({ length: RAISE_REVIEWS }, (_, index) =>
            review(
              `Raise ${index + 1} of ${RAISE_REVIEWS}`,
              { index },
              `Raised ${index + 1}.`,
            ),
          ),
          { do: "text", chunks: [SAYS.raised] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.large,
        steps: [
          review("A large review", { body: "x".repeat(largeBytes) }, SAYS.allowed),
          { do: "end" },
        ],
      },
      {
        when: STRESS.planned,
        steps: [
          { do: "plan", steps: ["completed", "in_progress", "pending"] },
          { do: "text", chunks: [SAYS.waiting] },
          { do: "wait-cancel" },
        ],
      },
      {
        when: STRESS.wait,
        steps: [{ do: "text", chunks: [SAYS.waiting] }, { do: "wait-cancel" }],
      },
      {
        when: STRESS.pause,
        steps: [
          { do: "text", chunks: [SAYS.pausing] },
          { do: "pause", ms: pauseMs },
          { do: "text", chunks: [SAYS.resumed] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.cut,
        steps: [{ do: "text", chunks: [SAYS.pausing] }, { do: "wait-cancel" }],
      },
      {
        when: STRESS.watch,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "create_thread",
            arguments: {},
            save: "thread",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "subscribe",
            arguments: { threadId: "${thread.threadId}", waitMs: 1500 },
            save: "watched",
            times: WATCH_CALLS,
          },
          // Once those end, a read is taken again: refusals hold nothing back.
          {
            do: "tool",
            server: "nessa-agents",
            tool: "subscribe",
            arguments: { threadId: "${thread.threadId}", replay: true, limit: 10 },
            save: "again",
          },
          { do: "text", chunks: [SAYS.watched + "${watched}"] },
          { do: "end" },
        ],
      },
      ...[STRESS.window, STRESS.browserWindow].map((when) => ({
        when,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "read_window",
            arguments: {},
            save: "window",
          },
          { do: "text", chunks: [SAYS.window + "${window}"] },
          { do: "end" },
        ],
      })),
      // The window tools, one turn each, with the arguments the check sends.
      // `keepErrors`, so a refusal is said back, not a failed turn.
      ...[
        [STRESS.arrangeWindow, "arrange_window"],
        [STRESS.showPanelTab, "show_panel_tab"],
        [STRESS.openThread, "open_thread"],
        [STRESS.focusPane, "focus_pane"],
        [STRESS.closePane, "close_pane"],
      ].map(([when, tool]) => ({
        when,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool,
            arguments: "${prompt.arguments}",
            save: "controlled",
            keepErrors: true,
          },
          { do: "text", chunks: [SAYS.control + "${controlled}"] },
          { do: "end" },
        ],
      })),
      {
        // Two panel widgets, from two servers, so the chat's panel has two
        // tabs. The window step opens them, changes the front tab, hides and
        // shows the panel, and switches chats.
        when: STRESS.panelTabs,
        steps: [
          { do: "tool", tool: "talk_board", arguments: {} },
          { do: "tool", server: "panelpin", tool: "panel_pin", arguments: {} },
          { do: "text", chunks: [SAYS.panelTabs] },
          { do: "end" },
        ],
      },
      {
        // A restored conversation the check opens. The agent is not asked
        // when the source is gone; this turn is the one a later send would hit.
        when: STRESS.restore,
        steps: [{ do: "text", chunks: [SAYS.restored, "${prompt.text}"] }, { do: "end" }],
      },
      {
        // Where the session works and what it was told, said back: a turn in
        // a channel is seen to run in the channel's folder, with its notes.
        when: STRESS.channel,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.channel + "${session.cwd}\n\n",
              SAYS.channelPrompt + "${session.systemPrompt}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.signIn,
        steps: [{ do: "auth-required" }],
      },
      {
        when: STRESS.loginExpired,
        steps: [{ do: "sign-in-expired" }],
      },
      {
        // The gateway's retry of the retry-once turn: its notice, then the
        // request. Listed first, as the first match answers.
        when: "The request was:\n\n" + STRESS.retryOnce,
        steps: [{ do: "text", chunks: [SAYS.recovered] }, { do: "end" }],
      },
      {
        when: STRESS.retryOnce,
        steps: [{ do: "fail", message: SAYS.overloaded }],
      },
      {
        when: STRESS.retrySpent,
        steps: [{ do: "fail", message: SAYS.overloaded }],
      },
      {
        when: STRESS.fail,
        steps: [
          { do: "text", chunks: [SAYS.beforeFailure] },
          { do: "fail", message: SAYS.failure },
        ],
      },
      ...[STRESS.parentStop, STRESS.ownedChild].map((when) => ({
        when,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "create_thread",
            arguments: {},
            save: "thread",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "send_message",
            arguments: {
              threadId: "${thread.threadId}",
              message: when === STRESS.parentStop ? STRESS.ownedSeed : STRESS.wait,
            },
            save: "sent",
          },
          {
            do: "text",
            chunks: [SAYS.owned, "${thread.threadId}", " ", "${sent.executionId}"],
          },
          { do: "wait-cancel" },
        ],
      })),
      {
        when: STRESS.ownedSeed,
        steps: [{ do: "text", chunks: ["Owned child seed completed"] }, { do: "end" }],
      },
      {
        when: STRESS.limit,
        steps: [{ do: "usage-limit" }],
      },
      {
        when: STRESS.publish,
        steps: [
          { do: "write", path: PUBLISHED_PATH, text: "first ${prompt.text}\n" },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PUBLISHED_PATH },
            save: "first",
          },
          { do: "write", path: PUBLISHED_PATH, text: "second ${prompt.text}\n" },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PUBLISHED_PATH },
            save: "second",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: "/etc/hosts" },
            save: "outside",
            keepErrors: true,
          },
          {
            do: "text",
            chunks: [
              SAYS.published,
              "${first.digest}",
              " | ",
              "${second.digest}",
              " | ",
              "${second.kept}",
              " | ",
              "${outside.error}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.agentPlan,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "update_plan",
            arguments: {
              steps: [
                { text: "Read the failing test", status: "done" },
                { text: "Find where the row is built", status: "in_progress" },
                { text: "Write the fix", status: "pending" },
              ],
            },
            save: "first",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "update_plan",
            arguments: { steps: [{ text: "two\nlines", status: "done" }] },
            save: "bad",
            keepErrors: true,
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "update_plan",
            arguments: {
              steps: [
                { text: "Read the failing test", status: "done" },
                {
                  text: "Find where the row is built",
                  status: "skipped",
                  note: "The test already names it",
                },
                { text: "Write the fix", status: "pending" },
              ],
            },
            save: "last",
          },
          {
            do: "text",
            chunks: [
              SAYS.planKept,
              "${first.steps}",
              " | ",
              "${bad.error}",
              " | ",
              "${last.settled}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.folder,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_read",
            arguments: { path: "notes.txt", offset: 0 },
            save: "read",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_list",
            arguments: { path: "" },
            save: "listed",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_read",
            arguments: { path: "../outside.txt" },
            save: "outside",
            keepErrors: true,
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_write",
            arguments: { path: "reply.txt", content: "written ${prompt.text}" },
            save: "written",
          },
          {
            do: "text",
            chunks: [
              SAYS.folder,
              "${read.content}",
              " | ",
              "${outside.error}",
              " | ",
              "${written.written}",
              " | ",
              "${listed.entries.0.name}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.largePage,
        steps: [
          { do: "write", path: LARGE_PAGE_PATH, text: LARGE_PAGE },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: LARGE_PAGE_PATH },
            save: "page",
          },
          { do: "text", chunks: [SAYS.published, "${page.digest}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.delegate,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "create_thread",
            arguments: {},
            save: "thread",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "send_message",
            arguments: {
              threadId: "${thread.threadId}",
              message: `${STRESS.reply} from the parent`,
            },
            save: "sent",
          },
          { do: "text", chunks: [SAYS.delegated, "${thread.threadId}"] },
          { do: "end" },
        ],
      },
      // Asks its owner one decision and ends its turn: the answer comes as
      // the person's next message, which its own turn answers.
      {
        when: STRESS.ask,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: ASK,
            save: "asked",
          },
          { do: "text", chunks: [SAYS.asked, "${asked.askId}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.answer,
        steps: [{ do: "text", chunks: [SAYS.answered, "${prompt.text}"] }, { do: "end" }],
      },
      {
        when: STRESS.requestAccess,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "request_access",
            arguments: ACCESS,
            save: "requested",
          },
          {
            do: "text",
            chunks: [
              SAYS.requested,
              "${requested.askId}",
              SAYS.ranAt,
              "${configuration.mode}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.approved,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.approvedAccess,
              "${prompt.text}",
              SAYS.ranAt,
              "${configuration.mode}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.issueWork,
        steps: [
          ...[
            ["my_issues", {}, "mine"],
            ["read_issue", { issueId: "${mine.issues.0.issueId}" }, "read"],
            [
              "post_to_issue",
              { issueId: "${read.issue.issueId}", body: ISSUE_PLAN, intent: "plan" },
              "plan",
            ],
            [
              "post_to_issue",
              { issueId: "${read.issue.issueId}", body: ISSUE_UPDATE, intent: "update" },
              "big",
            ],
            [
              "move_issue",
              {
                issueId: "${read.issue.issueId}",
                version: "${read.issue.version}",
                to: "review",
              },
              "moved",
            ],
            ["read_issue", { issueId: "${read.issue.issueId}" }, "again"],
            [
              "split_issue",
              {
                issueId: "${read.issue.issueId}",
                version: "${again.issue.version}",
                title: ISSUE_SPLIT_TITLE,
              },
              "child",
            ],
            ["read_text", { issueId: "${read.issue.issueId}" }, "text"],
          ].map(([tool, args, save]) => ({
            do: "tool",
            server: "nessa-issues",
            tool,
            arguments: args,
            save,
          })),
          {
            do: "text",
            chunks: [
              SAYS.issueWorked,
              ...["mine", "read", "plan", "big", "moved", "again", "child", "text"].map(
                (name) => `\n${name}=\${${name}}`,
              ),
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.issueMine,
        steps: [
          {
            do: "tool",
            server: "nessa-issues",
            tool: "my_issues",
            arguments: {},
            save: "mine",
          },
          { do: "text", chunks: [SAYS.issueMine, "\nmine=${mine}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.issueNotes,
        steps: [
          { do: "pause", ms: ISSUE_NOTES_HOLD_MS },
          { do: "text", chunks: [SAYS.issueNoted] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.changes,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "read_changes",
            arguments: {},
            save: "listed",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "set_change_guide",
            arguments: { version: "${listed.version}", guide: CHANGE_GUIDE },
            save: "guided",
            keepErrors: true,
          },
          {
            do: "text",
            chunks: [SAYS.changes, "\nlisted=${listed}", "\nguided=${guided}"],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.issueAsk,
        steps: [
          {
            do: "tool",
            server: "nessa-issues",
            tool: "ask_on_issue",
            arguments: {
              issueId: "${prompt.arguments.issueId}",
              question: "Ship the Safari fix first?",
              choices: [
                {
                  label: `${STRESS.answer} Safari first`,
                  consequence: "The Safari export is fixed first.",
                },
                {
                  label: `${STRESS.answer} Firefox first`,
                  consequence: "The Firefox upload is fixed first.",
                },
              ],
              recommended: 0,
              reason: "Most reports come from Safari.",
            },
            save: "ask",
            keepErrors: true,
          },
          { do: "text", chunks: [SAYS.issueAsked, "\nask=${ask}"] },
          { do: "end" },
        ],
      },
      {
        when: STRESS.issueLate,
        steps: [
          {
            do: "tool",
            server: "nessa-issues",
            tool: "post_to_issue",
            arguments: { issueId: "${prompt.arguments.issueId}", body: "A late note." },
            save: "post",
            keepErrors: true,
          },
          {
            do: "tool",
            server: "nessa-issues",
            tool: "move_issue",
            arguments: {
              issueId: "${prompt.arguments.issueId}",
              version: "${prompt.arguments.version}",
              to: "working",
            },
            save: "move",
            keepErrors: true,
          },
          {
            do: "text",
            chunks: [
              SAYS.issueLate,
              "\npost=${post}\nmove=${move}\nasked=${prompt.arguments}",
            ],
          },
          { do: "end" },
        ],
      },
      // Closes its own thread, as an agent whose work is done is told to:
      // the agent stops once this turn ends, and the next message opens it.
      {
        when: STRESS.close,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "close_thread",
            arguments: {},
            save: "closed",
          },
          { do: "text", chunks: [SAYS.closed, "${closed}"] },
          { do: "end" },
        ],
      },
      // A person asks a parent, which hands the work to a thread it creates
      // and waits for it. The thread follows the message back with read_turn
      // to the person's own words and says them. The parent then cannot close
      // a thread it did not create (the prompt names one), and closes its own.
      {
        when: STRESS.provenance,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "create_thread",
            arguments: {},
            save: "thread",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "send_message",
            arguments: { threadId: "${thread.threadId}", message: STRESS.originChild },
            save: "sent",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "subscribe",
            arguments: {
              threadId: "${thread.threadId}",
              executionId: "${sent.executionId}",
            },
            save: "waited",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "close_thread",
            arguments: "${prompt.arguments}",
            save: "refused",
            keepErrors: true,
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "close_thread",
            arguments: { threadId: "${thread.threadId}" },
            save: "closed",
          },
          {
            do: "text",
            chunks: [
              SAYS.provenance,
              "${thread.threadId}",
              " | ",
              "${refused.error}",
              " | ",
              "${closed.closing}",
              " | ",
              "${waited.turn.reply}",
            ],
          },
          { do: "end" },
        ],
      },
      {
        when: STRESS.originChild,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "read_turn",
            arguments: {
              threadId: "${prompt.source.conversationId}",
              executionId: "${prompt.source.executionId}",
              earlier: 3,
            },
            save: "chain",
          },
          {
            do: "text",
            chunks: [
              SAYS.origin,
              "${chain.startedBy}",
              " on ",
              "${chain.turns.0.device}",
              ": ",
              "${chain.turns.0.said}",
              SAYS.earlier,
              "${chain.earlier}",
            ],
          },
          { do: "end" },
        ],
      },
      // Sends to a thread and waits for its reply with one subscribe call,
      // as an agent is told to: the reply comes back in that call, and the
      // thread's report is then not sent. The thread runs on this computer,
      // like every thread, and stays in its parent's channel.
      {
        when: STRESS.await,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "create_thread",
            arguments: {},
            save: "thread",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "send_message",
            arguments: {
              threadId: "${thread.threadId}",
              message: `${STRESS.reply} awaited by the parent`,
            },
            save: "sent",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "subscribe",
            arguments: {
              threadId: "${thread.threadId}",
              executionId: "${sent.executionId}",
            },
            save: "waited",
          },
          {
            do: "text",
            chunks: [SAYS.awaited, "${thread.threadId}", ": ", "${waited.turn.reply}"],
          },
          { do: "end" },
        ],
      },
      ...enterpriseTurns({ agent }, STRESS),
      ...demoTurns(),
    ],
  }
}
