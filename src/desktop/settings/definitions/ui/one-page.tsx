import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useTeamRead } from "../../../teams/ui/use-team-read"
import { changedLines } from "../model/compare"
import {
  freeName,
  mainFile,
  refKey,
  titleOf,
  type Ref,
  type Saved,
} from "../model/definition"
import type { ToSave } from "../application/ports"
import { lookOf, lookToKeep } from "../model/look"
import { asTyped, changeOf, halvesOf, withEndingsOf } from "../model/words"
import { usePageFocus } from "../../ui/use-page-focus"
import type { Asked, Draft, OneTab, Place, VersionText, Work } from "../application/desk"
import { useOnDesk, useSaved } from "./definitions-context"
import { Editor } from "./editor"
import { Hero } from "./hero"
import { ItemMenu } from "./item-menu"
import { Lines } from "./lines"
import { Reader } from "./reader"
import { SkillsOfAgent } from "./skills-of-agent"
import { Turns } from "./turns"
import { Versions } from "./versions"

export interface Goes {
  readonly onList: () => void
  readonly onOpen: (ref: Ref) => void
}

const mostNote = 500

function useWork() {
  const { desk } = useSaved()
  const { work } = useOnDesk(desk)
  const keep = desk.keep
  const done = (saved: Work) => {
    if (desk.read().work === saved) keep(undefined)
  }
  return { work, keep, done }
}

function SaveDialog({
  latest,
  overtaken,
  before,
  after,
  onClose,
  onSave,
}: {
  latest: number
  overtaken: boolean
  before: Draft
  after: Draft
  onClose: () => void
  onSave: (note: string, useIt: boolean) => void
}) {
  const { busy } = useSaved()
  const [note, setNote] = useState("")
  const [lines] = useState(() => [
    ...changedLines(before.description, after.description),
    ...changedLines(before.body, after.body),
  ])
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && onClose()}
      title={`Save as version ${latest + 1}`}
      footer={
        <>
          <Button variant="ghost" disabled={busy} onClick={() => onSave(note, false)}>
            Save
          </Button>
          <Button disabled={busy} onClick={() => onSave(note, true)}>
            Save and use
          </Button>
        </>
      }
    >
      <div className="defs-form">
        {overtaken ? (
          <p>
            Version {latest} was saved while you were editing. What it changed is not in
            yours.
          </p>
        ) : null}
        <label>
          What changed
          <Input
            value={note}
            maxLength={mostNote}
            onChange={(event) => setNote(event.target.value)}
          />
        </label>
        <Lines lines={lines} />
      </div>
    </Dialog>
  )
}

function Discard({ onKeep, onDiscard }: { onKeep: () => void; onDiscard: () => void }) {
  return (
    <Dialog
      open
      size="sm"
      onOpenChange={(open) => !open && onKeep()}
      title="Discard your changes?"
      footer={
        <>
          <Button variant="ghost" onClick={onKeep}>
            Keep editing
          </Button>
          <Button variant="destructive" onClick={onDiscard}>
            Discard
          </Button>
        </>
      }
    />
  )
}

const asDraft = ({ about, body }: VersionText): Draft => ({
  description: about.description,
  body: asTyped(body),
})

const sameDraft = (a: Draft, b: Draft) =>
  a.body === b.body && a.description.trim() === b.description.trim()

export function OnePage({
  item,
  firstTab,
  onList,
  onOpen,
}: Goes & { item: Saved; firstTab: OneTab }) {
  const { gateway, act, saveAndUse, busy } = useSaved()
  const [tab, setTab] = useState(firstTab)
  const [chosen, setChosen] = useState<number>()
  const { work, keep, done } = useWork()
  const [asking, setAsking] = useState<{ readonly latest: number } | "discard">()
  const seen = chosen ?? item.inUse
  const main = mainFile(item.kind)
  const [shown] = useTeamRead(
    useCallback(async () => {
      const about = await gateway.get(item, seen)
      const file = await gateway.text(item, seen, main)
      return { about, file, ...halvesOf(file, about.bodyStart) }
    }, [gateway, item, seen, main]),
    `${refKey(item)}:${seen}`,
  )
  const version = shown.kind === "read" ? shown.value : undefined
  const from = work?.from
  const before = from && asDraft(from.text)
  const isChanged =
    work !== undefined && before !== undefined && !sameDraft(work.draft, before)
  const title = titleOf(item.name)
  usePageFocus(work ? "editor" : "page", () => undefined)

  const use = (next: number) =>
    void act(`Version ${next} could not be used`, () =>
      gateway.use(item, next, item.inUse),
    ).then(({ ok }) => {
      if (ok) setChosen(undefined)
    })

  const save = async (latest: number, note: string, useIt: boolean) => {
    if (!work || !from) return
    const { about, file, header, body } = from.text
    const files = about.files.map(({ path }) =>
      path === main
        ? changeOf(path, file, header + withEndingsOf(file, body, work.draft.body))
        : { path },
    )
    const description = work.draft.description.trim()
    const what = {
      files,
      note: note.trim(),
      ifLatest: latest,
      baseVersion: from.version,
      ...(description === about.description ? {} : { description }),
    }
    await send({ draft: work.draft, what, useIt })
  }

  const send = async (asked: Asked) => {
    if (!work || !from) return
    const isAll = asked.draft === work.draft
    const failed = `${title} could not be saved`
    const answer =
      asked.useIt && isAll
        ? await saveAndUse(failed, item, asked.what)
        : await act(failed, () => gateway.save(item, asked.what))
    setAsking(undefined)
    if (!answer.ok) {
      const unanswered = answer.why === "unanswered" ? asked : undefined
      keep({ ...work, unanswered })
    } else if (isAll) {
      done(work)
      setChosen(asked.useIt ? undefined : answer.now.version)
    } else {
      const latest = answer.now.version
      keep({ draft: work.draft, from: { ...from, latest } })
      setAsking({ latest })
    }
  }

  const cancel = () => {
    if (isChanged) setAsking("discard")
    else keep(undefined)
  }

  return (
    <div className="defs-one">
      <Hero
        kind={item.kind}
        name={item.name}
        look={lookOf(item, item.look)}
        description={version?.about.description ?? item.description}
        skills={item.runs?.skills ?? []}
        onList={work ? undefined : onList}
        onOpen={work ? undefined : onOpen}
        onSkills={work ? undefined : () => setTab("skills")}
      >
        {work ? null : <ItemMenu item={item} />}
        {item.archived ? (
          <Button
            size="sm"
            disabled={busy}
            onClick={() =>
              void act(`${title} could not be brought back`, () =>
                gateway.putAway(item, false),
              )
            }
          >
            Bring back
          </Button>
        ) : work ? null : (
          <Button
            size="sm"
            disabled={busy || !version}
            onClick={() => {
              if (!version) return
              setTab("text")
              keep({
                draft: asDraft(version),
                from: { version: seen, latest: item.latest, text: version },
              })
            }}
          >
            Edit
          </Button>
        )}
      </Hero>
      {item.latest > item.inUse && !item.archived && !work ? (
        <div className="defs-strip">
          <b>Version {item.latest} is not in use yet</b>
          <Button
            variant="secondary"
            size="28"
            disabled={busy}
            onClick={() => use(item.latest)}
          >
            Use version {item.latest}
          </Button>
        </div>
      ) : null}
      {work ? (
        <Editor
          draft={work.draft}
          onDraft={(draft) => keep({ ...work, draft })}
          busy={busy}
          onCancel={cancel}
          onSave={
            isChanged && work.draft.description.trim() !== ""
              ? () =>
                  work.unanswered
                    ? void send(work.unanswered)
                    : setAsking({ latest: item.latest })
              : undefined
          }
        />
      ) : (
        <Tabs value={tab} onValueChange={(next) => setTab(next as OneTab)}>
          <TabsList aria-label={title} className="defs-tabs">
            <TabsTrigger value="text">
              {item.kind === "agent" ? "Instructions" : "Text"}
            </TabsTrigger>
            {item.kind === "agent" ? (
              <TabsTrigger value="skills">Skills</TabsTrigger>
            ) : null}
            <TabsTrigger value="versions">Versions</TabsTrigger>
            <TabsTrigger value="turns">Turns</TabsTrigger>
          </TabsList>
          <TabsContent value="text">
            {shown.kind === "failed" ? (
              <ReadFailure text="It could not be read." retry={shown.retry} />
            ) : (
              <Reader
                item={item}
                seen={seen}
                version={version}
                onSeen={setChosen}
                onOpen={onOpen}
                onSkills={() => setTab("skills")}
                onVersions={() => setTab("versions")}
              />
            )}
          </TabsContent>
          <TabsContent value="skills">
            <SkillsOfAgent item={item} onOpen={onOpen} />
          </TabsContent>
          <TabsContent value="versions">
            <Versions
              item={item}
              onUse={use}
              onRead={(next) => {
                setChosen(next)
                setTab("text")
              }}
            />
          </TabsContent>
          <TabsContent value="turns">
            <Turns item={item} />
          </TabsContent>
        </Tabs>
      )}
      {asking && asking !== "discard" && from && before ? (
        <SaveDialog
          latest={asking.latest}
          overtaken={asking.latest > from.latest}
          before={before}
          after={work.draft}
          onClose={() => setAsking(undefined)}
          onSave={(note, useIt) => void save(asking.latest, note, useIt)}
        />
      ) : null}
      {asking === "discard" ? (
        <Discard
          onKeep={() => setAsking(undefined)}
          onDiscard={() => {
            setAsking(undefined)
            keep(undefined)
          }}
        />
      ) : null}
    </div>
  )
}

const nothing: Work = { draft: { description: "", body: "" } }

export function NewPage({
  place,
  onList,
  onOpen,
}: Goes & {
  place: Extract<Place, { at: "new" }>
}) {
  const { gateway, all, desk, act, saveAndUse, busy } = useSaved()
  const { ref: made, look } = place
  const { work = nothing, keep } = useWork()
  const [discarding, setDiscarding] = useState(false)
  const { draft } = work
  const title = titleOf(made.name)
  const description = draft.description.trim()
  const send = (at: Work, what: ToSave) => {
    const taken = all.filter(({ kind }) => kind === made.kind).map(({ name }) => name)
    const other = { ...made, name: freeName(made.name, taken) }
    return desk.during(async () => {
      const answer = await saveAndUse(
        `${title} could not be saved`,
        { ...made, inUse: at.landed ?? 0 },
        what,
        {
          definition_changed: `Another one is called that now. Yours is now called ${titleOf(other.name)}.`,
        },
      )
      if (answer.ok) return answer.now.version
      const isLost = answer.why === "unanswered"
      if (isLost) keep({ ...at, unanswered: { draft, what, useIt: true } })
      else if (answer.why === "definition_changed") {
        desk.go({ ...place, ref: other })
        keep({ draft })
      } else keep({ draft, ...(at.landed === undefined ? {} : { landed: at.landed }) })
      return undefined
    })
  }
  const save = () =>
    desk.during(async () => {
      const lost = work.unanswered
      let at: Work = work
      if (lost) {
        const landed = await send(work, lost.what)
        if (landed === undefined) return
        at = { draft, landed }
        keep(at)
      }
      if (lost?.draft !== draft) {
        const saved = await send(at, {
          files: [{ path: mainFile(made.kind), text: draft.body }],
          description,
          note: at.landed === undefined ? "First version" : "",
          ifLatest: at.landed ?? 0,
        })
        if (saved === undefined) return
      }
      await act(`The look of ${title} could not be saved`, () =>
        gateway.draw(made, lookToKeep(made.kind, look)),
      )
      keep(undefined)
      onOpen(made)
    })
  const cancel = () => {
    if (sameDraft(draft, nothing.draft)) leave()
    else setDiscarding(true)
  }
  const leave = () => {
    keep(undefined)
    onList()
  }
  return (
    <div className="defs-one">
      <Hero
        kind={made.kind}
        name={made.name}
        look={look}
        description={draft.description}
        skills={[]}
        onList={undefined}
        onOpen={undefined}
        onSkills={undefined}
      />
      <Editor
        draft={draft}
        onDraft={(next) => keep({ ...work, draft: next })}
        busy={busy}
        onCancel={cancel}
        onSave={
          description !== "" && draft.body.trim() !== "" ? () => void save() : undefined
        }
      />
      {discarding ? (
        <Discard onKeep={() => setDiscarding(false)} onDiscard={leave} />
      ) : null}
    </div>
  )
}
