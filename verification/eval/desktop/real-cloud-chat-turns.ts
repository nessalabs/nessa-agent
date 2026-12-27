import { TOLD, agentTool } from "./away-threads.ts"

export const NO_REAL_KEY = "sk-ant-made-up-0123456789-abcdef-0"
export const FOLDER_RUN = "nessa-real-run-"

export const TURNS_THERE = {
  files: "What is in the project there?",
  change: "Read the figures and change them.",
  read: "Read them too.",
  refused: "Read them once more.",
} as const

export const promptThere = (turn: string, file: string) =>
  `${turn} args:${JSON.stringify({ file, folder: file.slice(0, file.lastIndexOf("/")) })} :args`

const use = (save: string, args: object) =>
  agentTool("linked_folder", save, { path: "${prompt.arguments.file}", ...args })
const tell = (...chunks: readonly string[]) => ({ do: "text", chunks: [TOLD, ...chunks] })

export const stepsThere = (prompt: string) =>
  scenarioThere.turns.find(({ when }) => when !== undefined && prompt.includes(when))
    ?.steps ?? []

export const scenarioThere: {
  readonly turns: readonly { readonly when?: string; readonly steps: readonly object[] }[]
} = {
  turns: [
    {
      when: TURNS_THERE.files,
      steps: [
        { do: "write", path: "made.txt", text: "made there\n" },
        { do: "run", script: "cp kept.txt seen-there.txt" },
        tell("written"),
        { do: "end" },
      ],
    },
    {
      when: TURNS_THERE.change,
      steps: [
        use("early", { action: "read" }),
        use("asked", {
          action: "ask",
          path: "${prompt.arguments.folder}",
          why: "The figures for the report are there.",
        }),
        use("read", { action: "read" }),
        use("changed", {
          action: "edit",
          oldText: "sold: 4",
          newText: "sold: 5",
          version: "${read.version}",
        }),
        use("late", {
          action: "edit",
          oldText: "sold: 5",
          newText: "sold: 6",
          version: "${read.version}",
        }),
        tell("${early.error} | ${changed.written} | ${late.error}"),
        { do: "end" },
      ],
    },
    {
      when: TURNS_THERE.read,
      steps: [use("read", { action: "read" }), tell("${read.content}"), { do: "end" }],
    },
    {
      when: TURNS_THERE.refused,
      steps: [use("read", { action: "read" }), tell("${read.error}"), { do: "end" }],
    },
    { steps: [tell("nothing to do"), { do: "end" }] },
  ],
}
