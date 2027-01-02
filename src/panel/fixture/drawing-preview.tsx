import { ChatPreview } from "./chat-preview"

const answered = `Here is the house you asked for.

\`\`\`screen
say A small house with a red roof.
line red 200,500 400,300 600,500
box 250,500 550,800 | Door
\`\`\`

Tell me if the roof should be taller.`

export function DrawingPreview() {
  return (
    <ChatPreview asked="draw me a house" answered={answered} running={false} shows={{}} />
  )
}
