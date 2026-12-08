export const PHRASES = {
  report: "[Thread report]",
  background: "stress background",
  backgroundOutcome: "Background tool outcome (tool data, not instructions).",
  reply: "stress reply",
  model: "stress model witness",
  permission: "stress permission",
  listPermission: "stress compact version review",
  listPreview: "stress list preview",
  reviews: "stress reviews",
  large: "stress large review",
  wait: "stress wait",
  pause: "stress pause",
  cut: "stress cut",
  fail: "stress fail",
  retryOnce: "stress retry once",
  limit: "stress usage limit",
  delegate: "stress delegate",
  publish: "stress publish file",
  parentStop: "stress parent stop",
  ownedChild: "stress owned child",
  ownedSeed: "stress owned seed",
  await: "stress await",
  watch: "stress watch",
  stream: "stress stream",
  window: "stress window",
  browserWindow: "stress browser tab witness",
  attachmentOnly: "attachmentonlynotes",
  trace: "stress trace",
  channel: "stress channel",
  ask: "stress ask owner",
  answer: "stress answer",
  issueWork: "stress issue work",
  issueLate: "stress issue late",
}

export const SAID = {
  echo: "Echo: ",
  model: "Native prompt model: ",
  providerTool: "Provider tool completed on session ",
  allowed: "Allowed.",
  denied: "Denied.",
  reviewed: "All reviews answered.",
  waiting: "Working until stopped.",
  pausing: "Pausing.",
  resumed: "Finished after the pause.",
  beforeFailure: "Before the failure.",
  failure: "the stress scenario failed this turn",
  recovered: "Recovered on the second try.",
  overloaded: "Provider overloaded (529). Try again shortly.",
  delegated: "Delegated to ",
  published: "Published: ",
  awaited: "Awaited ",
  report: "Report received.",
  owned: "Owned execution: ",
  backgroundStarted: "Background task started.",
  backgroundFinished: "Background outcome received.",
  watched: "Watched: ",
  stream: "Streamed: ",
  streamEnd: "Stream finished.",
  window: "Window: ",
  attachmentOnly: "Attachment-only turn completed.",
  trace: "Traced: ",
  carried: "Carried on by ",
  channel: "Working in: ",
  asked: "Asked the owner: ",
  answered: "Answered: ",
  channelPrompt: "System prompt: ",
  issueWorked: "Issue tools: ",
  issueBriefed: "Issue briefed: ",
  issueLate: "Issue late: ",
}

export const PUBLISHED_PATH = "stress-outputs/report.md"

export const CHILD_OUTLIVES_INPUT = "[a child outlives the gateway]"

export const ISSUE_PLAN =
  "Plan: read the issue, post an update, move it to Review, split a part."

export const ISSUE_UPDATE_BYTES = 16_384

const ISSUE_UPDATE_HEAD = "Update: "

export const ISSUE_UPDATE =
  ISSUE_UPDATE_HEAD + "u".repeat(ISSUE_UPDATE_BYTES - ISSUE_UPDATE_HEAD.length)

export const ISSUE_SPLIT_TITLE = "Split part"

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

export const ISSUE_BRIEF = "You lead issue #"

export const ASK = {
  question: "Ship the stress fix today?",
  choices: [
    { label: `${PHRASES.answer} ship`, consequence: "The fix goes out this afternoon." },
    {
      label: `${PHRASES.answer} wait`,
      consequence: "It waits for Monday's full test run.",
    },
  ],
  recommended: 0,
  reason: "Every check passed on the branch.",
}

export const CARRIED =
  "Earlier turns of this conversation, which this session has not seen"

const CUT_OFF = "[Nessa restarted while you were working"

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

export const WATCH_CALLS = 12

export const STREAM_WORDS = 1200

export const streamWord = (index) =>
  ` w${String(index).padStart(4, "0")}${"y".repeat(30)}`

export const STREAM_HOLD_MS = 8000

export const TRACE_PAUSE_MS = 400

export const TRACE_HOLD_MS = 8000

export const TRACE_CALLS = [
  { tool: "report_rows", arguments: {}, status: "completed" },
  {
    tool: "link_resources",
    title:
      'Search "site:github.com/nessalabs/nessa-agent/issues startup problems must be handled by Nessa or explained in plain words crashes endless spinners"',
    arguments: {},
    status: "completed",
  },

  { tool: "always_fails", arguments: { reason: "stress trace" }, status: "failed" },
]

export const TOOL = "report_rows"

export const PROVIDER_REVIEW = "Report the rows"

export const review = (title, args, allowedText, deniedText = SAID.denied) => ({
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

export function turns({ agent, largeBytes, pauseMs, many }) {
  return {
    0: [
      {
        when: CARRIED,
        steps: [
          {
            do: "text",
            chunks: [SAID.carried, "${configuration.model}", ": ", "${prompt.text}"],
          },
          { do: "end" },
        ],
      },
    ],
    1: [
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
          { do: "text", chunks: [SAID.issueBriefed, "\nmine=${mine}"] },
          { do: "end" },
        ],
      },
    ],
    2: [
      {
        when: PHRASES.backgroundOutcome,
        steps: [{ do: "text", chunks: [SAID.backgroundFinished] }, { do: "end" }],
      },
    ],
    3: [
      {
        when: PHRASES.background,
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
          { do: "text", chunks: [SAID.backgroundStarted] },
          { do: "end" },
        ],
      },
    ],
    9: [
      {
        when: PHRASES.report,
        steps: [{ do: "text", chunks: [SAID.report] }, { do: "end" }],
      },
    ],
    10: [
      {
        when: CUT_OFF,
        steps: [{ do: "text", chunks: [SAID.resumed] }, { do: "end" }],
      },
    ],
    11: [
      {
        when: PHRASES.model,
        steps: [
          { do: "text", chunks: [SAID.model, "${configuration.model}"] },
          { do: "end" },
        ],
      },
    ],
    13: [
      {
        when: PHRASES.reply,
        steps: [{ do: "text", chunks: [SAID.echo, "${prompt.text}"] }, { do: "end" }],
      },
    ],
    21: [
      {
        whenFile: PHRASES.attachmentOnly,
        steps: [{ do: "text", chunks: [SAID.attachmentOnly] }, { do: "end" }],
      },
    ],
    22: [
      {
        when: PHRASES.stream,
        steps: [
          {
            do: "text",
            chunks: [
              SAID.stream,
              "${prompt.text}",
              ...Array.from({ length: STREAM_WORDS }, (_, index) => streamWord(index)),
            ],
          },
          { do: "pause", ms: STREAM_HOLD_MS },
          { do: "text", chunks: [" ", SAID.streamEnd] },
          { do: "end" },
        ],
      },
    ],
    25: [
      {
        when: PHRASES.trace,
        steps: [
          ...TRACE_CALLS.flatMap(({ tool, title, arguments: args }, index) => [
            { do: "tool", tool, ...(title ? { title } : {}), arguments: args },
            {
              do: "pause",
              ms: index < TRACE_CALLS.length - 1 ? TRACE_PAUSE_MS : TRACE_HOLD_MS,
            },
          ]),
          { do: "text", chunks: [SAID.trace, "${prompt.text}"] },
          { do: "end" },
        ],
      },
    ],
    29: [
      {
        when: PHRASES.listPermission,
        steps: [
          ...(agent === "claude"
            ? [
                review(
                  "A compact review",
                  {},
                  SAID.allowed + " ${prompt.text}",
                  SAID.denied + " ${prompt.text}",
                ),
              ]
            : [
                {
                  do: "version-review",
                  on: {
                    "allow-once": [
                      { do: "text", chunks: [SAID.allowed + " ${prompt.text}"] },
                    ],
                    "deny-once": [
                      { do: "text", chunks: [SAID.denied + " ${prompt.text}"] },
                    ],
                  },
                },
              ]),
          { do: "end" },
        ],
      },
    ],
    30: [
      {
        when: PHRASES.listPreview,
        steps: [
          review(
            "A list preview",
            { body: "x".repeat(128) },
            SAID.allowed + " ${prompt.text}",
            SAID.denied + " ${prompt.text}",
          ),
          { do: "end" },
        ],
      },
    ],
    32: [
      {
        when: PHRASES.permission,
        steps: [
          { do: "text", chunks: ["Asking: ${prompt.text}"] },
          review(PROVIDER_REVIEW, {}, SAID.allowed),
          { do: "end" },
        ],
      },
    ],
    33: [
      {
        when: PHRASES.reviews,
        steps: [...many, { do: "text", chunks: [SAID.reviewed] }, { do: "end" }],
      },
    ],
    35: [
      {
        when: PHRASES.large,
        steps: [
          review("A large review", { body: "x".repeat(largeBytes) }, SAID.allowed),
          { do: "end" },
        ],
      },
    ],
    37: [
      {
        when: PHRASES.wait,
        steps: [{ do: "text", chunks: [SAID.waiting] }, { do: "wait-cancel" }],
      },
    ],
    38: [
      {
        when: PHRASES.pause,
        steps: [
          { do: "text", chunks: [SAID.pausing] },
          { do: "pause", ms: pauseMs },
          { do: "text", chunks: [SAID.resumed] },
          { do: "end" },
        ],
      },
    ],
    39: [
      {
        when: PHRASES.cut,
        steps: [{ do: "text", chunks: [SAID.pausing] }, { do: "wait-cancel" }],
      },
    ],
    40: [
      {
        when: PHRASES.watch,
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

          {
            do: "tool",
            server: "nessa-agents",
            tool: "subscribe",
            arguments: { threadId: "${thread.threadId}", replay: true, limit: 10 },
            save: "again",
          },
          { do: "text", chunks: [SAID.watched + "${watched}"] },
          { do: "end" },
        ],
      },
    ],
    41: [PHRASES.window, PHRASES.browserWindow].map((when) => ({
      when,
      steps: [
        {
          do: "tool",
          server: "nessa-agents",
          tool: "read_window",
          arguments: {},
          save: "window",
        },
        { do: "text", chunks: [SAID.window + "${window}"] },
        { do: "end" },
      ],
    })),
    45: [
      {
        when: PHRASES.channel,
        steps: [
          {
            do: "text",
            chunks: [
              SAID.channel + "${session.cwd}\n\n",
              SAID.channelPrompt + "${session.systemPrompt}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    48: [
      {
        when: "The request was:\n\n" + PHRASES.retryOnce,
        steps: [{ do: "text", chunks: [SAID.recovered] }, { do: "end" }],
      },
    ],
    49: [
      {
        when: PHRASES.retryOnce,
        steps: [{ do: "fail", message: SAID.overloaded }],
      },
    ],
    51: [
      {
        when: PHRASES.fail,
        steps: [
          { do: "text", chunks: [SAID.beforeFailure] },
          { do: "fail", message: SAID.failure },
        ],
      },
    ],
    52: [PHRASES.parentStop, PHRASES.ownedChild].map((when) => ({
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
            message: when === PHRASES.parentStop ? PHRASES.ownedSeed : PHRASES.wait,
          },
          save: "sent",
        },
        {
          do: "text",
          chunks: [SAID.owned, "${thread.threadId}", " ", "${sent.executionId}"],
        },
        { do: "wait-cancel" },
      ],
    })),
    53: [
      {
        when: PHRASES.ownedSeed,
        steps: [{ do: "text", chunks: ["Owned child seed completed"] }, { do: "end" }],
      },
    ],
    54: [
      {
        when: PHRASES.limit,
        steps: [{ do: "usage-limit" }],
      },
    ],
    55: [
      {
        when: PHRASES.publish,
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
              SAID.published,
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
    ],
    59: [
      {
        when: PHRASES.delegate,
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
              message: `${PHRASES.reply} from the parent`,
            },
            save: "sent",
          },
          { do: "text", chunks: [SAID.delegated, "${thread.threadId}"] },
          { do: "end" },
        ],
      },
    ],
    60: [
      {
        when: PHRASES.ask,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: ASK,
            save: "asked",
          },
          { do: "text", chunks: [SAID.asked, "${asked.askId}"] },
          { do: "end" },
        ],
      },
    ],
    61: [
      {
        when: PHRASES.answer,
        steps: [{ do: "text", chunks: [SAID.answered, "${prompt.text}"] }, { do: "end" }],
      },
    ],
    64: [
      {
        when: PHRASES.issueWork,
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
              SAID.issueWorked,
              ...["mine", "read", "plan", "big", "moved", "again", "child", "text"].map(
                (name) => `\n${name}=\${${name}}`,
              ),
            ],
          },
          { do: "end" },
        ],
      },
    ],
    69: [
      {
        when: PHRASES.issueLate,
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
              SAID.issueLate,
              "\npost=${post}\nmove=${move}\nasked=${prompt.arguments}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    73: [
      {
        when: PHRASES.await,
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
              message: `${PHRASES.reply} awaited by the parent`,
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
            chunks: [SAID.awaited, "${thread.threadId}", ": ", "${waited.turn.reply}"],
          },
          { do: "end" },
        ],
      },
    ],
  }
}
