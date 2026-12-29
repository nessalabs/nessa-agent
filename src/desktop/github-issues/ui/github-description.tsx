import { useEffect, useState } from "react"
import type { GithubDescriptionOutcome } from "../adapters/github-feed-gateway"
import type { FeedItem } from "../model/github-issues-model"
import { safeHttpsUrl } from "../model/safe-https-url"
import { GithubMarkdown } from "./github-activity"
import { useGithubOpenUrl } from "./github-issues-context"
import { useGithubFeedGateway } from "./use-github-feed-gateway"

export function GithubDescriptionText({ item }: { item: FeedItem }) {
  const gateway = useGithubFeedGateway()
  const openUrl = useGithubOpenUrl()
  const url = safeHttpsUrl(item.url)
  const [outcome, setOutcome] = useState<GithubDescriptionOutcome | null>(() => {
    const description = gateway?.peekDescription?.(item.fullRepo, item.number)
    return description ? { ok: true, description } : null
  })
  useEffect(() => {
    let left = false
    void gateway?.readDescription?.(item.fullRepo, item.number).then((read) => {
      if (!left) setOutcome((shown) => (read.ok || !shown?.ok ? read : shown))
    })
    return () => {
      left = true
    }
  }, [gateway, item.fullRepo, item.number])

  if (!gateway?.readDescription) return null
  if (!outcome) return <div className="gh-md-note">Loading the description…</div>
  if (!outcome.ok) return <div className="gh-md-note">{outcome.sentence}</div>
  const { body, truncated } = outcome.description
  if (!body.trim()) return <div className="gh-md-note">No description.</div>
  return (
    <>
      <GithubMarkdown body={body} className="gh-md-desc" />
      {truncated ? (
        <div className="gh-md-note">
          The end is too long to show here.
          {url ? (
            <button type="button" className="gh-inline" onClick={() => openUrl(url)}>
              Read it on GitHub
            </button>
          ) : null}
        </div>
      ) : null}
    </>
  )
}
