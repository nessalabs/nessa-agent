import { contentQuotes, writtenContent } from "../../conversation"
import { QuoteSheet } from "../ui/quote-sheet"
import { QuoteTile } from "../ui/quote-tile"
import { ChatPreview } from "./chat-preview"

const PASSAGE = "The cache lives in the gateway process memory"
const WRITTEN = `<chat-quote>
> ${PASSAGE}

Is that safe across restarts?
</chat-quote>

<chat-quote>
> resets on restart
</chat-quote>

Please check.`

const nothing = () => {}

export function QuotesPreview({ name }: { name: string }) {
  const quotes = contentQuotes(writtenContent(WRITTEN))
  return (
    <div data-quotes={name} className="relative flex min-h-0 flex-1 flex-col">
      <ChatPreview
        asked={name === "sent" ? WRITTEN : "Where is the cache?"}
        answered={`${PASSAGE} and resets on restart.`}
        running={false}
        shows={{}}
      />
      {name === "held" ? (
        <span className="flex">
          {quotes.map((quote) => (
            <QuoteTile key={quote.id} quote={quote} onOpen={nothing} onRemove={nothing} />
          ))}
        </span>
      ) : null}
      {name === "open" && quotes[0] ? (
        <QuoteSheet
          passage={quotes[0]}
          onComment={() => true}
          onRemove={nothing}
          onClose={nothing}
          onReturnFocus={nothing}
        />
      ) : null}
    </div>
  )
}
