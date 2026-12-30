import { useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { useVaultUnlock } from "../../../vault"
import { IconButton } from "../../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  useAfterMenuCloses,
} from "../../ui/menu"
import { whenUnlocked } from "../application/give-key"
import type { ChatKeys, NamedSecretsGateway } from "../application/key-names"
import type { KeysOfChat } from "../model/chat-keys"
import { savedSecretDetail, type SavedSecret } from "../model/named-secrets"
import type { KeepIn, StepRow } from "../model/secret-step"
import { problemOfOneKey } from "../model/secret-words"
import { KeyFields } from "./key-fields"
import { useOneAtATime } from "./use-one-at-a-time"
import "./chat-keys-view.css"

const ADDING = " new"

export function ChatKeysView({
  gateway,
  sessionId,
  known: { saved, unread },
  keys: { asked, has, others },
  adding,
  onAdding,
  children,
}: {
  gateway: NamedSecretsGateway
  sessionId: string
  known: ChatKeys
  keys: KeysOfChat
  adding: boolean
  onAdding: (adding: boolean) => void
  children: ReactNode
}) {
  const unlock = useVaultUnlock()
  const { act, doing, refused } = useOneAtATime()
  const [changing, setChanging] = useState<string>()
  const look = () => void gateway.list(sessionId)
  const change = (
    what: string,
    put: () => ReturnType<typeof gateway.list>,
    unlockFirst = false,
  ) => act(what, () => whenUnlocked(unlock, put, { unlockFirst }))

  const isBare =
    asked.length + has.length + others.length === 0 && !adding && !saved?.vaultLocked
  if (saved === undefined && unread === undefined)
    return (
      <div className="chat-keys chat-keys-none" aria-busy="true">
        <p className="chat-keys-looking" role="status">
          Looking
        </p>
      </div>
    )
  if (saved === undefined || (isBare && unread !== undefined))
    return (
      <div className="chat-keys chat-keys-none" role="alert">
        <EmptyState
          title="Can’t show the keys"
          description="Nessa didn’t get an answer."
          action={
            <Button type="button" variant="tinted" size="sm" onClick={look}>
              Try again
            </Button>
          }
        />
      </div>
    )

  const keep = async (row: StepRow, keepIn: KeepIn) => {
    const put = () => gateway.keep(row, keepIn, sessionId)
    if (await change(ADDING, put, keepIn === "vault")) onAdding(false)
  }
  const replace = async (name: string, value: string) => {
    if (await change(name, () => gateway.replace(name, value, sessionId)))
      setChanging(undefined)
  }
  const problemOf = (what: string) => (refused?.what === what ? refused.why : undefined)
  const row = (secret: SavedSecret) => (
    <KeyRow
      key={secret.name}
      secret={secret}
      busy={doing !== undefined}
      problem={problemOf(secret.name)}
      isChanging={changing === secret.name}
      onChanging={(open) => setChanging(open ? secret.name : undefined)}
      onChange={(value) => void replace(secret.name, value)}
      onGive={() => void change(secret.name, () => gateway.lend(secret.name, sessionId))}
      onTakeBack={() =>
        void change(secret.name, () => gateway.revoke(secret.name, sessionId))
      }
    />
  )
  if (isBare)
    return (
      <div className="chat-keys chat-keys-none" role="status">
        <EmptyState
          title="No keys"
          description="When the agent needs a key, it asks for it here."
          action={
            <Button
              type="button"
              variant="tinted"
              size="sm"
              onClick={() => onAdding(true)}
            >
              Add a key
            </Button>
          }
        />
      </div>
    )
  return (
    <div className="chat-keys">
      <div className="chat-keys-list">
        {unread === undefined ? null : (
          <p className="chat-keys-note" role="alert">
            This may be out of date.{" "}
            <button type="button" onClick={look}>
              Try again
            </button>
          </p>
        )}
        {adding ? (
          <section className="chat-keys-new" aria-labelledby="chat-keys-new">
            <h3 id="chat-keys-new">New key</h3>
            <KeyFields
              label="New key"
              busy={doing !== undefined}
              problem={problemOf(ADDING)}
              focused
              onKeep={(next, keepIn) => void keep(next, keepIn)}
              onCancel={() => onAdding(false)}
            >
              {(submit) => (
                <FormActs
                  busy={doing !== undefined}
                  onCancel={() => onAdding(false)}
                  save="Save to vault"
                >
                  <Button
                    type="button"
                    variant="tinted"
                    size="30"
                    disabled={doing !== undefined}
                    onClick={() => submit("memory")}
                  >
                    Use in this chat
                  </Button>
                </FormActs>
              )}
            </KeyFields>
          </section>
        ) : null}
        {asked.length > 0 ? (
          <section aria-labelledby="chat-keys-asked">
            <h3 id="chat-keys-asked">Asked for</h3>
            <div className="chat-keys-asked">{children}</div>
          </section>
        ) : null}
        {has.length > 0 ? (
          <section aria-labelledby="chat-keys-has">
            <h3 id="chat-keys-has">This chat can use</h3>
            <ul>{has.map(row)}</ul>
          </section>
        ) : null}
        {others.length > 0 ? (
          <section aria-labelledby="chat-keys-others">
            <h3 id="chat-keys-others">Your other keys</h3>
            <ul>{others.map(row)}</ul>
          </section>
        ) : null}
        {saved.vaultLocked ? (
          <p className="chat-keys-note">
            The vault is locked, so the keys in it aren’t shown.{" "}
            <button type="button" onClick={() => void unlock()}>
              Unlock
            </button>
          </p>
        ) : null}
      </div>
    </div>
  )
}

function FormActs({
  busy,
  onCancel,
  save,
  children,
}: {
  busy: boolean
  onCancel: () => void
  save: string
  children?: ReactNode
}) {
  return (
    <div className="chat-keys-acts">
      <Button type="button" variant="ghost" size="30" disabled={busy} onClick={onCancel}>
        Cancel
      </Button>
      {children}
      <Button type="submit" size="30" disabled={busy}>
        {save}
      </Button>
    </div>
  )
}

function KeyRow({
  secret,
  busy,
  problem,
  isChanging,
  onChanging,
  onChange,
  onGive,
  onTakeBack,
}: {
  secret: SavedSecret
  busy: boolean
  problem: Parameters<typeof problemOfOneKey>[0] | undefined
  isChanging: boolean
  onChanging: (open: boolean) => void
  onChange: (value: string) => void
  onGive: () => void
  onTakeBack: () => void
}) {
  const { name, inSession } = secret
  const after = useAfterMenuCloses()
  const more = useRef<HTMLButtonElement>(null)
  const cancel = () => {
    onChanging(false)
    more.current?.focus()
  }
  return (
    <li className="chat-key" data-chat-key={name} data-given={inSession || undefined}>
      <div className="chat-key-row">
        <span className="chat-key-words">
          <span className="chat-key-name" title={name}>
            {name}
          </span>
          {problem && !isChanging ? (
            <span className="chat-key-detail" data-refused="" role="alert">
              {problemOfOneKey(problem)}
            </span>
          ) : (
            <span className="chat-key-detail">{savedSecretDetail(secret)}</span>
          )}
        </span>
        {inSession ? null : (
          <Button
            type="button"
            variant="tinted"
            size="28"
            shape="pill"
            disabled={busy}
            aria-label={`Use ${name} in this chat`}
            onClick={onGive}
          >
            Use here
          </Button>
        )}
        <DropdownMenu onOpenChange={after.onOpenChange}>
          <DropdownMenuTrigger ref={more} asChild>
            <IconButton
              icon="moreHorizontal"
              label={`More for ${name}`}
              disabled={busy}
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" onCloseAutoFocus={after.onCloseAutoFocus}>
            <MenuItem onSelect={after.choose(() => onChanging(true))}>
              Change key…
            </MenuItem>
            {inSession ? <MenuItem onSelect={onTakeBack}>Take back</MenuItem> : null}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      {isChanging ? (
        <KeyFields
          name={name}
          label={`Change ${name}`}
          busy={busy}
          problem={problem}
          focused
          onKeep={({ value }) => onChange(value)}
          onCancel={cancel}
        >
          {() => <FormActs busy={busy} onCancel={cancel} save="Change" />}
        </KeyFields>
      ) : null}
    </li>
  )
}
