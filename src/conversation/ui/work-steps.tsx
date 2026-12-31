import { ToolPayload } from "./tool-payload"
import { ToolCall, ToolCallTrigger, ToolCallContent } from "@nessa-ui/react/tool-call"
import { AgentMarkdown } from "./agent-markdown"
import type { AgentToolView, WorkStep } from "./agent-transcript-view"

export default function WorkSteps({ work }: { work: WorkStep[] }) {
  return (
    <div className="flex flex-col gap-4 select-text">
      {work.map((step) => (
        <div key={step.key}>
          {step.text !== undefined && <AgentMarkdown>{step.text}</AgentMarkdown>}
          {step.thought !== undefined && (
            <div className="nessa-work-thought">
              <AgentMarkdown>{step.thought}</AgentMarkdown>
            </div>
          )}
          {step.tool && <ToolRow tool={step.tool} />}
        </div>
      ))}
    </div>
  )
}

function ToolRow({ tool }: { tool: AgentToolView }) {
  return (
    <ToolCall
      status={
        tool.status === "failed"
          ? "error"
          : ["running", "pending"].includes(tool.status)
            ? "running"
            : "complete"
      }
    >
      <ToolCallTrigger meta={tool.status === "completed" ? undefined : tool.status}>
        {tool.title}
      </ToolCallTrigger>
      <ToolCallContent>
        {tool.input && (
          <>
            <p className="text-xs text-muted-foreground">Input</p>
            <div
              className="max-h-60 min-w-0 overflow-auto"
              role="region"
              aria-label="Tool input"
              tabIndex={0}
            >
              <ToolPayload text={tool.input} />
            </div>
          </>
        )}
        <p className="text-xs text-muted-foreground">Output</p>
        <div
          className="max-h-80 min-w-0 overflow-auto"
          role="region"
          aria-label="Tool output"
          tabIndex={0}
        >
          <ToolPayload text={tool.details || "No additional details provided."} />
        </div>
      </ToolCallContent>
    </ToolCall>
  )
}
