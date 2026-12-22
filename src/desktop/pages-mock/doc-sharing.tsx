import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { Cancel, Frame } from "./frame"
import { showScene } from "./driver"
import {
  addressOf,
  mockState,
  privateAddressOf,
  setMock,
  useMock,
  type Member,
  type Role,
} from "./model"
import { Avatar, LinkRow, MemberRow, Pick } from "./publish-dialog"
import "./publish.css"

type DocReach = "private" | "public"
type Unlock = "mine" | "servers"

const readers: Readonly<Record<DocReach, string>> = {
  private: "Only people you add",
  public: "Anyone with the link",
}
const unlockers: Readonly<Record<Unlock, string>> = {
  mine: "Only me and people I share with",
  servers: "Nessa’s servers too",
}

const back = () => setMock({ docAsk: null })

export function DocShare() {
  const ask = useMock((state) => state.docAsk)
  if (ask === "public") return <GoPublic />
  if (ask === "private") return <GoPrivate />
  return (
    <Frame title="Share Lisbon notes">
      <DocReachRow />
      <DocLink />
      <DocPeople />
      <div className="pm-foot">
        <UnlockNote />
        <button
          type="button"
          className="pm-text"
          onClick={() => showScene("page-doc", keptDoc())}
        >
          All settings
        </button>
      </div>
    </Frame>
  )
}

function keptDoc() {
  const { docPublic, docAddress, docServers, serversUnlock, docPeople } = mockState()
  return { docPublic, docAddress, docServers, serversUnlock, docPeople }
}

function DocLink() {
  const open = useMock((state) => state.docPublic)
  const address = useMock((state) => state.docAddress)
  return (
    <LinkRow
      address={open ? addressOf(address) : privateAddressOf("doc", "lisbon-notes")}
      onOpen={() =>
        open ? showScene("doc-public", { docAddress: address }) : showScene("doc-guest")
      }
    />
  )
}

export function DocReachRow() {
  const open = useMock((state) => state.docPublic)
  return (
    <div className="pm-row">
      <span className="pm-row-name">Who can read it</span>
      <Pick<DocReach>
        value={open ? "public" : "private"}
        names={readers}
        label="Who can read it"
        onPick={(next) => {
          if ((next === "public") !== open) setMock({ docAsk: next, dialog: "doc" })
        }}
      />
    </div>
  )
}

export function DocUnlockRow() {
  const open = useMock((state) => state.docPublic)
  const servers = useMock((state) => state.docServers ?? state.serversUnlock)
  if (open) return null
  return (
    <div className="pm-row pm-row-wide">
      <span className="pm-row-name">Who can unlock it</span>
      <Pick<Unlock>
        value={servers ? "servers" : "mine"}
        names={unlockers}
        label="Who can unlock it"
        onPick={(next) => setMock({ docServers: next === "servers" })}
      />
    </div>
  )
}

export function UnlockNote() {
  const open = useMock((state) => state.docPublic)
  const servers = useMock((state) => state.docServers ?? state.serversUnlock)
  if (open) return <span>People sign in to edit.</span>
  return (
    <span>{servers ? "Nessa’s servers can unlock this." : "End-to-end encrypted."}</span>
  )
}

function GoPublic() {
  const [address, setAddress] = useState("lisbon-notes")
  return (
    <Frame
      title="Make Lisbon notes public?"
      footer={
        <>
          <Button variant="tinted" size="30" onClick={back}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={address === ""}
            onClick={() =>
              setMock({ docPublic: true, docAsk: null, docAddress: address })
            }
          >
            Make public
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        Anyone with the link will be able to read it, without an account. Earlier versions
        and comments stay private, and only people you add can edit.
      </p>
      <label className="pm-address-field">
        <input
          aria-label="Address"
          value={address}
          spellCheck={false}
          size={Math.max(4, address.length)}
          onChange={(event) =>
            setAddress(event.target.value.toLowerCase().replace(/[^a-z0-9-]/g, "-"))
          }
        />
        <span>-saurav.nessa.page</span>
      </label>
    </Frame>
  )
}

function GoPrivate() {
  const people = useMock((state) => state.docPeople)
  const [dropped, setDropped] = useState<readonly string[]>([])
  return (
    <Frame
      title="Make Lisbon notes private?"
      footer={
        <>
          <Button variant="tinted" size="30" onClick={back}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            onClick={() =>
              setMock({
                docPublic: false,
                docAsk: null,
                docPeople: people.filter((each) => !dropped.includes(each.id)),
              })
            }
          >
            Make private
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        The public link stops working. Copies people already made stay with them. Who
        keeps access?
      </p>
      <div className="pm-rows pm-keep">
        {people
          .filter((member) => member.role !== "owner")
          .map((member) => (
            <label key={member.id} className="pm-row">
              <Avatar member={member} />
              <span className="pm-row-text">
                <span className="pm-row-name">{member.name}</span>
              </span>
              <Checkbox
                aria-label={member.name}
                checked={!dropped.includes(member.id)}
                onChange={(event) => {
                  const keep = event.currentTarget.checked
                  setDropped((now) =>
                    keep ? now.filter((id) => id !== member.id) : [...now, member.id],
                  )
                }}
              />
            </label>
          ))}
      </div>
    </Frame>
  )
}

const whereabouts = (member: Member) =>
  member.invited ? "Invited" : member.here ? "Here now" : "Away"

export function DocPeople() {
  const people = useMock((state) => state.docPeople)
  const [email, setEmail] = useState("")
  const add = () => {
    const name = email.split("@")[0]?.trim()
    if (!name || !email.includes("@")) return
    setMock({
      docPeople: [
        ...people.filter((each) => each.id !== name),
        {
          id: name,
          name: name.slice(0, 1).toUpperCase() + name.slice(1),
          role: "edit",
          here: false,
          invited: true,
        },
      ],
    })
    setEmail("")
  }
  return (
    <>
      <div className="pm-link">
        <input
          aria-label="Add someone by email"
          placeholder="Add someone by email"
          value={email}
          onChange={(event) => setEmail(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") add()
          }}
        />
        <Button variant="inverse" size="28" disabled={!email.includes("@")} onClick={add}>
          Add
        </Button>
      </div>
      <ul className="pm-rows">
        {people.map((member) => (
          <MemberRow
            key={member.id}
            member={member}
            here={whereabouts(member)}
            onRole={(role: Role) =>
              setMock({
                docPeople: people.map((each) =>
                  each.id === member.id ? { ...each, role } : each,
                ),
              })
            }
            onRemove={() =>
              setMock({ docPeople: people.filter((each) => each.id !== member.id) })
            }
          />
        ))}
      </ul>
    </>
  )
}

export function UnlockSetting() {
  const servers = useMock((state) => state.serversUnlock)
  return (
    <div className="pm-row pm-row-wide">
      <span className="pm-row-text">
        <span className="pm-row-name">Who can unlock my things</span>
        <small>
          {servers
            ? "Stored encrypted. Our servers can unlock them for you and your agents."
            : "Nessa can’t read them. Lose every device and your recovery code, and they’re gone."}
        </small>
      </span>
      <Pick<Unlock>
        value={servers ? "servers" : "mine"}
        names={unlockers}
        label="Who can unlock my things"
        onPick={(next) => {
          if (next === "mine") setMock({ serversUnlock: false })
          else if (!servers) setMock({ dialog: "unlock" })
        }}
      />
    </div>
  )
}

export function UnlockAsk() {
  return (
    <Frame
      title="Let Nessa’s servers unlock your things?"
      footer={
        <>
          <Cancel />
          <Button
            variant="inverse"
            size="30"
            onClick={() => setMock({ serversUnlock: true, dialog: null })}
          >
            Allow
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        Agents in Nessa Cloud can then work on them, even while your computers are off.
        Your things stay encrypted when stored, but they are no longer end-to-end
        encrypted. You can turn this off again.
      </p>
    </Frame>
  )
}

export function CloudAgentAsk() {
  return (
    <Frame
      title="Your agent can’t open Lisbon notes there"
      footer={
        <>
          <Button variant="tinted" size="30" onClick={() => setMock({ dialog: null })}>
            Run on this computer
          </Button>
          <Button
            variant="inverse"
            size="30"
            onClick={() => setMock({ docServers: true, dialog: null })}
          >
            Allow for this doc
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        It’s end-to-end encrypted, so nothing in Nessa Cloud can read it. You can let
        Nessa’s servers unlock this one doc, or keep the work here.
      </p>
    </Frame>
  )
}

export function ApproveServer() {
  return (
    <Frame
      title="Approve Cloud box?"
      footer={
        <>
          <Cancel label="Not now" />
          <Button variant="inverse" size="30" onClick={() => setMock({ dialog: null })}>
            Approve
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        It will unlock your synced artifacts, like your other computers. The company that
        hosts it could reach what is on it.
      </p>
    </Frame>
  )
}
