import { ChatPreview } from "./chat-preview"

const shell = (command: string, reason: string) =>
  JSON.stringify({ server: "nessa", tool: "shell", arguments: { command, reason } })
const tools = [
  {
    toolId: "1",
    turnId: "run",
    title: "mcp.nessa.shell",
    kind: "execute",
    status: "completed",
    input: shell("ls ~/Documents", "Look for a saved parking ticket"),
    details: "ticket.pdf",
  },
  {
    toolId: "2",
    turnId: "run",
    title: "mcp__github__list_issues",
    kind: "other",
    status: "failed",
    input: "{}",
    details: "Not signed in",
  },
]

export function WorkPreview() {
  return (
    <ChatPreview
      asked="what is the fine for parking at a hydrant in Vancouver"
      answered="It is $100, or $60 if you pay within 14 days."
      running={false}
      tools={tools}
      shows={{}}
      worked={[
        { kind: "thought", text: "**Researching Vancouver parking fines**" },
        { kind: "tool", toolId: "1" },
        {
          kind: "text",
          text: '::browser-complete{title="Checked browser availability"}',
        },
        { kind: "tool", toolId: "2" },
      ]}
    />
  )
}
