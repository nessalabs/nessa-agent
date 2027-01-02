import { contentQuotes, writtenContent } from "../../conversation"
import { QuoteSheet } from "../ui/quote-sheet"
import { QuoteTile } from "../ui/quote-tile"
import { sampleDictation } from "../../dictation/fixture/sample-dictation"
import { DictationProvider } from "../../dictation/ui/dictation-context"
import { SpeechNotice } from "../ui/speech-notice"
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

const LINK = `Look at https://customerservice.example.com/app/results/${"kw/opening-hours/".repeat(4)} today`
const SAID: Readonly<Record<string, string>> = { sent: WRITTEN, link: LINK }

const nothing = () => {}
const dictation = sampleDictation()

export function QuotesPreview({ name }: { name: string }) {
  const quotes = contentQuotes(writtenContent(WRITTEN))
  return (
    <div data-quotes={name} className="relative flex min-h-0 flex-1 flex-col">
      <DictationProvider dictation={dictation}>
        <ChatPreview
          asked={(Object.hasOwn(SAID, name) && SAID[name]) || "Where is the cache?"}
          answered={`${PASSAGE} and resets on restart.`}
          running={false}
          shows={{}}
          onReply={() => null}
        />
      </DictationProvider>
      {name === "deaf" ? (
        <SpeechNotice
          notice={{
            title: "The microphone may still be on",
            body: "Quit Nessa to be sure it is off.",
          }}
          onDismiss={nothing}
        />
      ) : null}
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
