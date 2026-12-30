import type { PermissionAsk, PermissionChoice } from "../../conversation"

const options: readonly PermissionChoice[] = [
  { id: "allow", label: "Allow once", effect: "allow", remembers: false },
  { id: "deny", label: "Deny", effect: "deny", remembers: false },
  {
    id: "nessa.remember.allow",
    label: "Always allow in this project",
    effect: "allow",
    remembers: true,
  },
  {
    id: "nessa.remember.deny",
    label: "Always deny in this project",
    effect: "deny",
    remembers: true,
  },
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
  options,
  origin: { kind: "harness" },
  ask: "tool",
  ...more,
})

const edits = ["groceries.md", "packing.md", "ideas.md"].map((file) =>
  sample(file, "Edit", {
    file_path: `/Users/sam/Notes/${file}`,
    old_string: "eggs\n",
    new_string: "eggs\nmilk\n",
  }),
)

export const permissionSamples = {
  command: [
    sample("command", "Bash", {
      command: "du -sh ~/Downloads",
      description: "Measure the Downloads folder",
    }),
  ],
  long: [
    sample("long", "Bash", {
      command: Array.from({ length: 30 }, (_, line) => `echo "line ${line + 1}"`).join(
        "\n",
      ),
    }),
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
    sample("app", "mcp__linear__create_issue", {
      title: "Login fails on Safari",
      priority: "High",
    }),
  ],
  page: [
    sample(
      "page",
      "browser_read",
      {},
      { browser: { tool: "browser_read", site: "airline.example" } },
    ),
  ],
  timer: [
    sample("timer", "mcp__nessa-workflows__schedule_message", {
      text: "20 minutes are up",
      inMinutes: 20,
    }),
  ],
} satisfies Readonly<Record<string, readonly PermissionAsk[]>>
