import {
  PHRASES as SHARED_PHRASES,
  SAID as SHARED_SAID,
  PROVIDER_REVIEW,
  TOOL,
  review,
} from "./shared.mjs"

export const PHRASES = {
  question: "stress question",
  providerStart: "stress provider start",
  providerTool: "stress provider tool",
  providerReopen: "stress provider reopen",
  raise: "stress raise access",
  steer: "stress steer",
  retrySpent: "stress retry spent",
  signIn: "stress sign in",
  loginExpired: "stress login expired",
  agentPlan: "stress agent plan",
  close: "stress close",
  provenance: "stress provenance",
  originChild: "stress origin child",
  long: "stress long",
  oversized: "stress oversized",
  requestAccess: "stress request access",
  approved: "Approve",
  changes: "stress changes",
}

export const SAID = {
  providerSession: "Provider session: ",
  questionAnswer: "Question answer: ",
  raised: "Finished at the raised access.",
  planKept: "Plan kept: ",
  closed: "Closing this thread: ",
  provenance: "Provenance: ",
  origin: "Asked by ",
  earlier: " | before that: ",
  long: "Long answer: ",
  oversized: "Oversized answer: ",
  requested: "Requested access: ",
  approvedAccess: "The person answered the access request: ",
  ranAt: ", ran at ",
  changes: "Change tools: ",
}

const STRESS = { ...SHARED_PHRASES, ...PHRASES }

const SAYS = { ...SHARED_SAID, ...SAID }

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

export const ACCESS = {
  access: "auto",
  reason: "The stress toolchain installs outside the project.",
}

export const RAISE_REVIEWS = 3

export const PROVIDER_TOOL = TOOL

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

export function turns({
  agent,
  longChunks,
  longChunkBytes,
  oversizedChunks,
  providerToolReply,
}) {
  return {
    14: [STRESS.providerStart, STRESS.providerReopen].map((when) => ({
      when,
      steps: [
        {
          do: "text",
          chunks: [SAYS.providerSession, "${session.opening}", " ", "${session.id}"],
        },
        { do: "end" },
      ],
    })),
    15: [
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
    ],
    17: [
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
    ],
    18: [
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
    ],
    31: [
      {
        when: STRESS.question,
        steps: [
          { do: "question", ...QUESTION, save: "asked" },
          { do: "text", chunks: [SAYS.questionAnswer, "${asked}"] },
          { do: "end" },
        ],
      },
    ],
    34: [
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
    ],
    46: [
      {
        when: STRESS.signIn,
        steps: [{ do: "auth-required" }],
      },
    ],
    47: [
      {
        when: STRESS.loginExpired,
        steps: [{ do: "sign-in-expired" }],
      },
    ],
    50: [
      {
        when: STRESS.retrySpent,
        steps: [{ do: "fail", message: SAYS.overloaded }],
      },
    ],
    56: [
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
    ],
    62: [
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
    ],
    63: [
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
    ],
    67: [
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
    ],
    70: [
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
    ],
    71: [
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
    ],
    72: [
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
    ],
  }
}
