import { linkToSend } from "../model/page"
import { isBusy } from "./change-note"
import { LinkRow } from "./link-row"
import type { LiveProps } from "./live-page"
import "./publish.css"

export function PageLinkRow({
  sharing,
  page,
  onAsk,
  mayOpen = true,
}: Pick<LiveProps, "sharing" | "page" | "onAsk"> & { mayOpen?: boolean }) {
  const link = linkToSend(page)
  if (link === undefined)
    return <p className="publish-lead">The link can’t be shown right now.</p>
  return (
    <>
      <LinkRow url={link} mayOpen={mayOpen} />
      {page.access === "link" ? (
        <div className="publish-link-note">
          <span>Whoever has this link can pass it on.</span>
          <button
            type="button"
            className="publish-text"
            disabled={isBusy(sharing)}
            onClick={() => onAsk("new_link")}
          >
            New link…
          </button>
        </div>
      ) : null}
    </>
  )
}
