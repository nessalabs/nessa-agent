import { PHRASES as SHARED_PHRASES, SAID as SHARED_SAID } from "./shared.mjs"

export const PHRASES = {
  planned: "stress planned",
  issueMine: "stress issue mine",
  issueNotes: "stress issue notes",
  issueAsk: "stress issue ask",
}

export const SAID = {
  issueMine: "Issues mine: ",
  issueNoted: "Issue notes read.",
  issueAsked: "Issue asked: ",
}

const STRESS = { ...SHARED_PHRASES, ...PHRASES }

const SAYS = { ...SHARED_SAID, ...SAID }

export const ISSUE_NOTES_HOLD_MS = 1_500

export function turns() {
  return {
    36: [
      {
        when: STRESS.planned,
        steps: [
          { do: "plan", steps: ["completed", "in_progress", "pending"] },
          { do: "text", chunks: [SAYS.waiting] },
          { do: "wait-cancel" },
        ],
      },
    ],
    65: [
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
    ],
    66: [
      {
        when: STRESS.issueNotes,
        steps: [
          { do: "pause", ms: ISSUE_NOTES_HOLD_MS },
          { do: "text", chunks: [SAYS.issueNoted] },
          { do: "end" },
        ],
      },
    ],
    68: [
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
    ],
  }
}
