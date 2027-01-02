import { useState } from "react"
import type { DefinitionKind } from "../model/definition"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { definitionBounds } from "../application/limits"
import { nameFrom, titleOf, type Ref, type Saved } from "../model/definition"
import { hueNames, icons, lookOf, lookToKeep, shapes, type Look } from "../model/look"
import { follow, Plate, Someone, tint } from "./art"
import { useSaved } from "./definitions-context"
import { ChoiceRow } from "./choice-row"

function Stage({
  kind,
  look,
  happy,
}: {
  kind: DefinitionKind
  look: Look
  happy: boolean
}) {
  return (
    <div className="defs-stage" key={kind === "agent" ? look.shape : look.icon}>
      {kind === "agent" ? (
        <Someone look={look} happy={happy} />
      ) : (
        <Plate look={look} size={132} />
      )}
    </div>
  )
}

function LookChoices({
  kind,
  look,
  onLook,
}: {
  kind: DefinitionKind
  look: Look
  onLook: (look: Look) => void
}) {
  return (
    <>
      {kind === "agent" ? (
        <ChoiceRow
          className="defs-shapes"
          item="defs-shape"
          label="Shape"
          values={shapes}
          value={look.shape}
          onChange={(shape) => onLook({ ...look, shape })}
          draw={(shape) => <Someone look={{ ...look, shape }} />}
        />
      ) : (
        <ChoiceRow
          className="defs-shapes"
          item="defs-shape"
          label="Icon"
          values={icons}
          value={look.icon}
          onChange={(icon) => onLook({ ...look, icon })}
          draw={(icon) => <Plate look={{ ...look, icon }} size={36} />}
        />
      )}
      <ChoiceRow
        className="defs-dots-row"
        item="defs-dot"
        label="Color"
        values={hueNames}
        value={look.hue}
        onChange={(hue) => onLook({ ...look, hue })}
        styleOf={tint}
      />
    </>
  )
}

export function LookDialog({ item, onClose }: { item: Saved; onClose: () => void }) {
  const { gateway, act, busy } = useSaved()
  const [look, setLook] = useState(() => lookOf(item, item.look))
  const title = titleOf(item.name)
  const save = async () => {
    const answer = await act(`${title} could not be changed`, () =>
      gateway.draw(item, lookToKeep(item.kind, look)),
    )
    if (answer.ok) onClose()
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={title}
      footer={
        <Button className="defs-create" disabled={busy} onClick={() => void save()}>
          Save
        </Button>
      }
    >
      <div className="defs-make" style={tint(look.hue)} onPointerMove={follow}>
        <Stage kind={item.kind} look={look} happy />
        <LookChoices kind={item.kind} look={look} onLook={setLook} />
      </div>
    </Dialog>
  )
}

const firstLook: Look = { hue: "amber", shape: "star", icon: "review" }

export function MakeDialog({
  kind,
  onClose,
  onMake,
}: {
  kind: DefinitionKind
  onClose: () => void
  onMake: (ref: Ref, look: Look) => void
}) {
  const { all } = useSaved()
  const [typed, setTyped] = useState("")
  const [look, setLook] = useState(firstLook)
  const name = nameFrom(typed, definitionBounds.nameCharacters)
  const problem =
    typed.trim() === ""
      ? undefined
      : name === ""
        ? "Use letters from a to z"
        : all.some((each) => each.kind === kind && each.name === name)
          ? "This name is taken"
          : undefined
  const ready = name !== "" && problem === undefined
  const make = () => {
    if (ready) onMake({ kind, name }, look)
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={kind === "agent" ? "New agent" : "New skill"}
      footer={
        <Button className="defs-create" disabled={!ready} onClick={make}>
          Create
        </Button>
      }
    >
      <form
        className="defs-make"
        style={tint(look.hue)}
        onPointerMove={follow}
        onSubmit={(event) => {
          event.preventDefault()
          make()
        }}
      >
        <Stage kind={kind} look={look} happy={ready} />
        <div className="defs-name">
          <Input
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            aria-label="Name"
            placeholder="Name"
            aria-invalid={problem !== undefined || undefined}
            autoComplete="off"
            autoFocus
          />
          {problem ? <small role="alert">{problem}</small> : null}
        </div>
        <LookChoices kind={kind} look={look} onLook={setLook} />
      </form>
    </Dialog>
  )
}
