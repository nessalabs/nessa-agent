import { ChatTypingIndicator } from "@nessa-ui/react/chat-bubbles"

export function Thinking({ motion }: { motion: boolean }) {
  if (motion) return <ChatTypingIndicator label="Nessa is typing" />
  return (
    <div
      role="status"
      aria-label="Nessa is typing"
      data-slot="chat-typing-indicator"
      className="flex items-center gap-1 self-start rounded-[1.125rem] bg-accent px-3.5 py-3"
    >
      {[0, 1, 2].map((dot) => (
        <span
          key={dot}
          data-slot="chat-typing-dot"
          className="size-2 rounded-full bg-muted-foreground opacity-35"
        />
      ))}
    </div>
  )
}

export function Starting() {
  return (
    <div
      role="status"
      aria-label="Starting the agent"
      className="self-start rounded-[1.125rem] bg-accent px-3.5 py-2.5 text-sm text-muted-foreground"
    >
      Starting the agent…
    </div>
  )
}

export function WaitingForAnswer() {
  return (
    <p role="status" className="nessa-text-3 px-1 text-muted-foreground">
      Waiting for your answer
    </p>
  )
}
