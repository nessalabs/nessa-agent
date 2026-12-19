import { ChatComposerAction } from "@nessa-ui/react/chat-composer"
import { ChatComposerMarkdownEditor } from "@nessa-ui/react/chat-composer-markdown-editor"
import { PillComposer, PillComposerRow } from "@nessa-ui/react/pill-composer"
import { createRoot } from "react-dom/client"
import type { ApprovalModeChoice } from "../../conversation"
import { ComposerTray } from "../ui/composer-tray"
import { WaveformIcon } from "../ui/waveform-icon"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"

const modes: readonly ApprovalModeChoice[] = [
  { id: "ask", name: "Ask", description: "Ask before each tool" },
  { id: "auto", name: "Auto", description: "Run safe tools" },
  { id: "full", name: "Full", description: "Run anything" },
]

const quiet = new URLSearchParams(window.location.search).has("quiet")

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  <main className="bg-background text-foreground flex min-h-screen flex-col justify-end p-4">
    <PillComposer generating={false} onSubmit={() => {}}>
      <PillComposerRow>
        <ComposerTray
          disabled={false}
          onChoose={() => {}}
          onSignOut={() => {}}
          onOpenNessa={() => {}}
          approval={quiet ? undefined : { mode: "ask", modes, onChange: () => {} }}
        />
        <ChatComposerMarkdownEditor placeholder="Ask me anything" aria-label="Message" />
        <ChatComposerAction
          className="nessa-composer-control"
          aria-label="Start voice input"
          title="Start voice input"
        >
          <WaveformIcon className="size-[18px]" />
        </ChatComposerAction>
      </PillComposerRow>
    </PillComposer>
  </main>,
)
