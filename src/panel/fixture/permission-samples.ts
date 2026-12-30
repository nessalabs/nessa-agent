import type { PermissionAsk, PermissionChoice } from "../../conversation"

const lasting = (covers: string): readonly PermissionChoice[] => [
  {
    id: "nessa.remember.allow",
    label: `Always allow ${covers}`,
    effect: "allow",
    remembers: true,
  },
  {
    id: "nessa.remember.deny",
    label: `Never allow ${covers}`,
    effect: "deny",
    remembers: true,
  },
]

const once: readonly PermissionChoice[] = [
  { id: "allow", label: "Allow once", effect: "allow", remembers: false },
  { id: "deny", label: "Deny", effect: "deny", remembers: false },
]

const sample = (
  id: string,
  toolName: string,
  input: unknown,
  more: Partial<PermissionAsk> = {},
): PermissionAsk => ({
  reviewId: id.padEnd(32, "0"),
  turnId: "run",
  permissionId: id,
  toolId: id,
  title: toolName,
  toolName,
  argumentsJson: JSON.stringify(input),
  options: once,
  origin: { kind: "harness" },
  ask: "tool",
  ...more,
})

const saying = (covers: string) => ({ options: [...once, ...lasting(covers)] })

const edits = ["groceries.md", "packing.md", "ideas.md"].map((file) =>
  sample(
    file,
    "Edit",
    {
      file_path: `/Users/sam/Notes/${file}`,
      old_string: "eggs\n",
      new_string: "eggs\nmilk\n",
    },
    saying("changes in sam/Notes"),
  ),
)

export const permissionSamples = {
  command: [
    sample(
      "command",
      "Bash",
      {
        command: "du -sh ~/Downloads",
        description: "Measure the Downloads folder",
      },
      saying("this command"),
    ),
  ],
  long: [
    sample(
      "long",
      "Bash",
      {
        command: Array.from({ length: 30 }, (_, line) => `echo "line ${line + 1}"`).join(
          "\n",
        ),
      },
      saying("this command"),
    ),
  ],
  push: [
    sample(
      "push",
      "Bash",
      { command: "git push origin fix-login" },
      {
        push: {
          remote: "origin",
          branch: "fix-login",
          commits: [
            { id: "0123456789", title: "Keep people signed in on Safari" },
            { id: "9876543210", title: "Test the sign in page" },
          ],
          more: 0,
          forced: false,
        },
      },
    ),
  ],
  secret: [
    sample("secret", "mcp__nessa-secrets__run_with_secrets", {
      command: "./status.sh",
      secrets: ["STATUS_KEY"],
    }),
  ],
  several: edits,
  app: [
    sample(
      "app",
      "mcp__linear__create_issue",
      {
        title: "Login fails on Safari",
        priority: "High",
      },
      saying("create_issue in linear"),
    ),
  ],
  page: [
    sample(
      "page",
      "browser_read",
      {},
      {
        browser: { tool: "browser_read", site: "airline.example" },
        ...saying("reading this site"),
      },
    ),
  ],
  timer: [
    sample("timer", "mcp__nessa-workflows__schedule_message", {
      text: "20 minutes are up",
      inMinutes: 20,
    }),
  ],
} satisfies Readonly<Record<string, readonly PermissionAsk[]>>
