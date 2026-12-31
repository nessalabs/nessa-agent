import type { ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { copyIcon, useCopy } from "../../ui/use-copy"
import { IconButton } from "../../ui/icon-button"
import { curlOf } from "../model/curl"
import {
  fileSays,
  isAsking,
  sheetOf,
  type Did,
  type Page,
  type Sheet,
} from "../model/page"
import { sameText, type RequestText } from "../model/request"
import { labelOf, refusalWords } from "../model/request-words"
import { RequestAnswer } from "./request-answer"
import { RequestForm } from "./request-form"
import { RequestChoice, RequestsList } from "./requests-list"
import "./requests-view.css"

export function RequestsView({ page, did }: { page: Page; did: (event: Did) => void }) {
  const { found, notFound, open } = page
  const sheet = sheetOf(page)
  if (open === undefined || sheet === undefined) {
    if (page.asking.some(({ about }) => about === "find")) return <Says />
    const look = () => did({ did: "look" })
    return notFound ? (
      <Says
        title="Can’t look for requests"
        words={refusalWords(notFound)}
        act={{ label: "Try again", press: look }}
      />
    ) : (
      <Says
        title="No requests yet"
        words={
          found?.hasMore
            ? "The folder has more files than Nessa looks through."
            : "Nessa lists the requests in the project’s .http files. An agent can write them."
        }
        act={{ label: "New request", press: () => did({ did: "write_own" }) }}
      />
    )
  }
  return (
    <div className="requests-page">
      <RequestsList page={page} did={did} />
      <div className="requests-main">
        <RequestBar page={page} did={did} sheet={sheet} />
        <OpenRequest key={open} page={page} did={did} sheet={sheet} id={open} />
      </div>
    </div>
  )
}

function Says({
  title,
  words,
  act,
}: {
  title?: string
  words?: string
  act?: { readonly label: string; readonly press: () => void }
}) {
  return (
    <div className="requests-page">
      <div className="requests-main" aria-busy={title === undefined || undefined}>
        <div className="requests-none" role="status">
          {title === undefined ? (
            <p className="requests-looking">Looking</p>
          ) : (
            <EmptyState
              title={title}
              description={words}
              action={
                act ? (
                  <Button type="button" variant="tinted" size="sm" onClick={act.press}>
                    {act.label}
                  </Button>
                ) : undefined
              }
            />
          )}
        </div>
      </div>
    </div>
  )
}

type OfOpen = {
  page: Page
  did: (event: Did) => void
  sheet: Sheet
  id: string
}

function RequestBar({ page, did, sheet }: Omit<OfOpen, "id">) {
  const { listed, text } = sheet
  return (
    <div className="requests-bar">
      <span className="requests-name" title={listed.address}>
        {labelOf(listed)}
      </span>
      <RequestChoice page={page} did={did} />
      <span className="requests-gap" />
      {text ? <CopyCurl text={text} /> : null}
    </div>
  )
}

function CopyCurl({ text }: { text: RequestText }) {
  const command = curlOf(text)
  const copies = useCopy(command ?? "")
  if (!copies) return null
  const { said, copy } = copies
  return (
    <IconButton
      icon={copyIcon(said)}
      label={
        said === "copied"
          ? "Copied"
          : said === "refused"
            ? "Couldn’t copy"
            : "Copy as cURL"
      }
      disabled={command === undefined}
      onClick={copy}
    />
  )
}

function Told({ children, act }: { children: ReactNode; act?: ReactNode }) {
  return (
    <p className="requests-told" role="status">
      <span>{children}</span>
      {act}
    </p>
  )
}

function OpenRequest({ page, did, sheet, id }: OfOpen) {
  const { text, outcome, unread } = sheet
  const isReading = isAsking(page, "text", id)
  const readAgain = (label: string) => (
    <button type="button" disabled={isReading} onClick={() => did({ did: "read_again" })}>
      {label}
    </button>
  )
  if (text === undefined)
    return (
      <div className="requests-none" role="status">
        {unread && !isReading ? (
          <EmptyState
            title="Can’t show this request"
            description={refusalWords(unread)}
            action={
              unread === "too_large" || fileSays(page, id) === "gone" ? undefined : (
                <Button
                  type="button"
                  variant="tinted"
                  size="sm"
                  onClick={() => did({ did: "read_again" })}
                >
                  Try again
                </Button>
              )
            }
          />
        ) : (
          <p className="requests-looking">Looking</p>
        )}
      </div>
    )
  const says = fileSays(page, id)
  const isSending = isAsking(page, "send", id)
  return (
    <>
      <RequestForm
        text={text}
        isSending={isSending}
        onType={(next) => did({ did: "type", text: next })}
        onSend={() => did({ did: "send", id, text })}
      />
      {page.notFound ? (
        <Told
          act={
            <button type="button" onClick={() => did({ did: "look" })}>
              Try again
            </button>
          }
        >
          Can’t look for {page.found ? "changes" : "the project’s requests"}.{" "}
          {refusalWords(page.notFound)}
        </Told>
      ) : null}
      {says === "gone" ? <Told>This request isn’t in the files any more.</Told> : null}
      {unread && says !== "gone" ? (
        <Told act={readAgain("Try again")}>
          Can’t read the file’s text. {refusalWords(unread)}
        </Told>
      ) : says === "not_listed" ? (
        <Told act={readAgain("Use the file’s")}>
          There is no room for this request in the list, so changes to it don’t show.
        </Told>
      ) : says === "other" ? (
        <Told act={readAgain("Use the file’s")}>The file has changed.</Told>
      ) : null}
      {outcome ? (
        <RequestAnswer outcome={outcome} isChanged={!sameText(outcome.sent, text)} />
      ) : (
        <div className="requests-none" aria-busy={isSending || undefined}>
          {isSending ? (
            <p className="requests-looking" role="status">
              Waiting for the answer
            </p>
          ) : null}
        </div>
      )}
    </>
  )
}
