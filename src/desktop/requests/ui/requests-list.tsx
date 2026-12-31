import { DesktopIcon } from "../../ui/icons"
import { ChoiceMenu } from "../../ui/choice-menu"
import {
  fileSays,
  isTyped,
  listedNow,
  ownRequest,
  sheetOf,
  type Did,
  type Page,
} from "../model/page"
import type { Listed } from "../model/request"
import { labelOf } from "../model/request-words"
import { MethodWord } from "./method-word"

const shownNow = (page: Page, listed: Listed): Listed => {
  const text = sheetOf(page, listed.id)?.text
  return text ? { ...listed, method: text.method, address: text.address } : listed
}

const groupsOf = (page: Page) => {
  const groups = new Map<string, Listed[]>()
  for (const listed of listedNow(page)) {
    const file = listed.file ?? "Not in a file"
    groups.set(file, [...(groups.get(file) ?? []), shownNow(page, listed)])
  }
  return [...groups]
}

const noteOf = (page: Page, id: string): string | undefined => {
  if (fileSays(page, id) === "gone") return "Not in the files any more"
  const sheet = sheetOf(page, id)
  return id !== ownRequest && sheet && isTyped(sheet) ? "Changed here" : undefined
}

export function RequestsList({ page, did }: { page: Page; did: (event: Did) => void }) {
  const hasOwn = sheetOf(page, ownRequest) !== undefined
  return (
    <nav className="requests-list" aria-label="Requests">
      {groupsOf(page).map(([file, all]) => (
        <section key={file} aria-label={file}>
          <h3 title={file}>{file}</h3>
          {all.map((listed) => {
            const note = noteOf(page, listed.id)
            const label = labelOf(listed)
            return (
              <button
                key={listed.id}
                type="button"
                aria-current={listed.id === page.open ? "true" : undefined}
                aria-description={note}
                data-gone={fileSays(page, listed.id) === "gone" || undefined}
                title={[`${listed.method} ${listed.address}`, note]
                  .filter(Boolean)
                  .join("\n")}
                onClick={() => did({ did: "pick", id: listed.id })}
              >
                <MethodWord method={listed.method} />
                <span className="requests-label">{label}</span>
                {note ? <span className="requests-changed" aria-hidden="true" /> : null}
              </button>
            )
          })}
        </section>
      ))}
      {page.found?.hasMore ? (
        <p className="requests-note">There are more than are listed here.</p>
      ) : null}
      {hasOwn ? null : (
        <button
          type="button"
          className="requests-new"
          onClick={() => did({ did: "write_own" })}
        >
          <DesktopIcon name="add" />
          New request
        </button>
      )}
    </nav>
  )
}

const NEW = "new"

export function RequestChoice({ page, did }: { page: Page; did: (event: Did) => void }) {
  const hasOwn = sheetOf(page, ownRequest) !== undefined
  const listed = groupsOf(page).flatMap(([file, all]) =>
    all.map((each) => ({
      id: `id ${each.id}`,
      label: labelOf(each),
      section: file,
      face: (
        <span className="requests-face">
          <MethodWord method={each.method} />
          <span className="requests-label">{labelOf(each)}</span>
        </span>
      ),
    })),
  )
  return (
    <ChoiceMenu
      label="Request"
      tone="quiet"
      className="requests-choice"
      value={page.open === undefined ? undefined : `id ${page.open}`}
      options={[
        ...listed,
        ...(hasOwn ? [] : [{ id: NEW, label: "New request", section: "Not in a file" }]),
      ]}
      onChange={(id) =>
        did(id === NEW ? { did: "write_own" } : { did: "pick", id: id.slice(3) })
      }
    />
  )
}
