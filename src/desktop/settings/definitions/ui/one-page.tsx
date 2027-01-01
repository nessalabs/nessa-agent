import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useTeamRead } from "../../../teams/ui/use-team-read"
import { saveAndUse } from "../application/changes"
import { changedLines } from "../model/compare"
import { mainFile, refKey, titleOf, type Ref, type Saved } from "../model/definition"
import { lookOf, lookToKeep, type Look } from "../model/look"
import { asTyped, changeOf, firstFile, halvesOf, withEndingsOf } from "../model/words"
import { useSaved } from "./definitions-context"
import { Editor, type Draft } from "./editor"
import { Hero } from "./hero"
import { ItemMenu } from "./item-menu"
import { Lines } from "./lines"
import { Reader } from "./reader"
import { SkillsOfAgent } from "./skills-of-agent"
import { Turns } from "./turns"
import { Versions } from "./versions"

export type OneTab = "text" | "skills" | "versions" | "turns"

export interface Goes {
  readonly onList: () => void
  readonly onOpen: (ref: Ref) => void
}

const mostNote = 500

function SaveDialog({
  item,
  before,
  after,
  onClose,
  onSave,
}: {
  item: Saved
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
      onOpenChange={(open) => !open && onClose()}
      title={`Save as version ${item.latest + 1}`}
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

const sameDraft = (a: Draft, b: Draft) =>
  a.body === b.body && a.description.trim() === b.description.trim()

export function OnePage({
  item,
  firstTab,
  onList,
  onOpen,
}: Goes & { item: Saved; firstTab: OneTab }) {
  const { gateway, act, busy } = useSaved()
  const [tab, setTab] = useState(firstTab)
  const [chosen, setChosen] = useState<number>()
  const [draft, setDraft] = useState<Draft>()
  const [asking, setAsking] = useState<"save" | "discard">()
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
  const before: Draft | undefined = version && {
    description: version.about.description,
    body: asTyped(version.body),
  }
  const isChanged =
    draft !== undefined && before !== undefined && !sameDraft(draft, before)
  const title = titleOf(item.name)

  const use = (next: number) =>
    void act(`Version ${next} could not be used`, () =>
      gateway.use(item, next, item.inUse),
    ).then(({ ok }) => {
      if (ok) setChosen(undefined)
    })

  const save = async (note: string, useIt: boolean) => {
    if (!draft || !version) return
    const { about, file, header, body } = version
    const files = about.files.map(({ path }) =>
      path === main
        ? changeOf(path, file, header + withEndingsOf(body, draft.body))
        : { path },
    )
    const description = draft.description.trim()
    const what = {
      files,
      note: note.trim(),
      ifLatest: item.latest,
      baseVersion: seen,
      ...(description === about.description ? {} : { description }),
    }
    const answer = await act(`${title} could not be saved`, () =>
      useIt ? saveAndUse(gateway, item, what) : gateway.save(item, what),
    )
    setAsking(undefined)
    if (!answer.ok) return
    setDraft(undefined)
    setChosen(useIt ? undefined : answer.now.version)
  }

  const cancel = () => {
    if (isChanged) setAsking("discard")
    else setDraft(undefined)
  }

  return (
    <div className="defs-one">
      <Hero
        kind={item.kind}
        name={item.name}
        look={lookOf(item, item.look)}
        description={version?.about.description ?? item.description}
        skills={item.runs?.skills ?? []}
        onList={draft ? undefined : onList}
        onOpen={onOpen}
        onSkills={() => setTab("skills")}
      >
        {draft ? null : (
          <>
            <ItemMenu item={item} />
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
            ) : (
              <Button
                size="sm"
                disabled={!before}
                onClick={() => {
                  setTab("text")
                  setDraft(before)
                }}
              >
                Edit
              </Button>
            )}
          </>
        )}
      </Hero>
      {item.latest > item.inUse && !item.archived && !draft ? (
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
      {draft ? (
        <Editor
          draft={draft}
          onDraft={setDraft}
          onCancel={cancel}
          onSave={
            isChanged && draft.description.trim() !== ""
              ? () => setAsking("save")
              : undefined
          }
        />
      ) : (
        <>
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
          </Tabs>
          {tab === "text" ? (
            shown.kind === "failed" ? (
              <ReadFailure text="It could not be read." retry={shown.retry} />
            ) : (
              <Reader
                item={item}
                seen={seen}
                version={version}
                onSeen={setChosen}
                onOpen={onOpen}
                onSkills={() => setTab("skills")}
              />
            )
          ) : null}
          {tab === "skills" ? <SkillsOfAgent item={item} onOpen={onOpen} /> : null}
          {tab === "versions" ? (
            <Versions
              item={item}
              onUse={use}
              onRead={(next) => {
                setChosen(next)
                setTab("text")
              }}
            />
          ) : null}
          {tab === "turns" ? <Turns item={item} /> : null}
        </>
      )}
      {asking === "save" && draft && before ? (
        <SaveDialog
          item={item}
          before={before}
          after={draft}
          onClose={() => setAsking(undefined)}
          onSave={(note, useIt) => void save(note, useIt)}
        />
      ) : null}
      {asking === "discard" ? (
        <Discard
          onKeep={() => setAsking(undefined)}
          onDiscard={() => {
            setAsking(undefined)
            setDraft(undefined)
          }}
        />
      ) : null}
    </div>
  )
}

const nothing: Draft = { description: "", body: "" }

export function NewPage({
  made,
  look,
  onList,
  onOpen,
}: Goes & { made: Ref; look: Look }) {
  const { gateway, act, busy } = useSaved()
  const [draft, setDraft] = useState(nothing)
  const [discarding, setDiscarding] = useState(false)
  const title = titleOf(made.name)
  const description = draft.description.trim()
  const save = async () => {
    const answer = await act(`${title} could not be saved`, async () => {
      const saved = await gateway.save(made, {
        files: [
          {
            path: mainFile(made.kind),
            text: firstFile(made.name, description, draft.body),
          },
        ],
        note: "First version",
        ifLatest: 0,
      })
      if (saved.ok) await gateway.draw(made, lookToKeep(made.kind, look))
      return saved
    })
    if (answer.ok) onOpen(made)
  }
  const cancel = () => {
    if (sameDraft(draft, nothing)) onList()
    else setDiscarding(true)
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
        onOpen={onOpen}
        onSkills={undefined}
      />
      <Editor
        draft={draft}
        onDraft={setDraft}
        onCancel={cancel}
        onSave={
          description !== "" && draft.body.trim() !== "" && !busy
            ? () => void save()
            : undefined
        }
      />
      {discarding ? (
        <Discard onKeep={() => setDiscarding(false)} onDiscard={onList} />
      ) : null}
    </div>
  )
}
