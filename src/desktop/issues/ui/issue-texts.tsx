import { useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import "./issue-texts.css"

export function DescriptionCut({ cut }: { cut: boolean | undefined }) {
  return cut ? (
    <p className="issue-text-cut" data-description-cut>
      Cut here. GitHub has the whole description.
    </p>
  ) : null
}

export function WholeComment({
  preview,
  read,
  render,
}: {
  preview: string
  read: () => Promise<string>
  render: (text: string) => ReactNode
}) {
  const [whole, setWhole] = useState<
    | { state: "cut" }
    | { state: "reading" }
    | { state: "read"; text: string }
    | { state: "failed" }
  >({ state: "cut" })
  if (whole.state === "read") return render(whole.text)
  const readRest = async () => {
    if (whole.state === "reading") return
    setWhole({ state: "reading" })
    try {
      setWhole({ state: "read", text: await read() })
    } catch {
      setWhole({ state: "failed" })
    }
  }
  return (
    <>
      {render(preview)}
      <p className="issue-text-cut">
        {whole.state === "failed" ? "The rest could not be read. " : null}
        <Button
          variant="plain"
          size="24"
          data-whole-comment
          disabled={whole.state === "reading"}
          onClick={() => void readRest()}
        >
          {whole.state === "reading" ? "Reading…" : "Show the rest"}
        </Button>
      </p>
    </>
  )
}

export function IssueComment({
  seed,
  name,
  intent,
  head,
  children,
  after,
}: {
  seed: string
  name: string
  intent?: string
  head?: ReactNode
  children: ReactNode
  after?: ReactNode
}) {
  return (
    <div className="issue-comment">
      <RandomAvatar className="issue-comment-avatar" seed={seed} name={name} />
      <div className="issue-comment-box-body" data-intent={intent}>
        <header className="issue-comment-head">
          <bdi>
            <strong>{name}</strong>
          </bdi>
          {head}
        </header>
        <div className="issue-comment-text">{children}</div>
        {after}
      </div>
    </div>
  )
}
