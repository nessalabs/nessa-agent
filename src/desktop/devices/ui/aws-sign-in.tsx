import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { LoadingText } from "@nessa-ui/react/loading-text"
import {
  AwsSetupErrorCode,
  type AwsRegion,
  type AwsSignInView,
} from "@nessa/client/internal"
import { useCallback, useEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { ChoiceMenu } from "../../ui/choice-menu"
import type { AwsAnswer, AwsSignInGateway } from "../adapters/aws-setup-gateway"
import { laterAnswer } from "../model/aws-setup"
import { awsAccountsNamed, awsSignInFailure, awsSignInOpen } from "../model/aws-sign-in"
import { AwsField } from "./aws-field"
import { AwsRows } from "./aws-row"

const FILTERED_FROM = 8

const overtaken: ReadonlySet<string | undefined> = new Set([
  AwsSetupErrorCode.AwsSignInMovedOn,
  AwsSetupErrorCode.AwsSignInNotOpen,
])

const goneWords = "Nessa restarted, which ended the sign-in. Sign in again."

function refusalWords(refusal: AwsSetupErrorCode | undefined): string {
  switch (refusal) {
    case AwsSetupErrorCode.NotSupported:
      return "This gateway does not sign in to AWS. Use Nessa on your own computer."
    case AwsSetupErrorCode.AuditUnavailable:
      return "Nessa could not keep its record of this sign-in, so it went no further. Check the disk."
    case AwsSetupErrorCode.AwsProfileUnknown:
      return "That account is no longer in the AWS files."
    case AwsSetupErrorCode.AwsNoBrowserSignIn:
      return "That account gets its keys another way. Sign in to it where you set it up."
    default:
      return "Nessa could not reach its gateway. Try again."
  }
}

export interface AwsSigningIn {
  readonly view: AwsSignInView | undefined
  readonly open: boolean
  readonly busy: boolean
  readonly lost: boolean
  readonly problem: string | undefined
  begin(region: string, startUrl?: string): void
  renew(profile: string): void
  choose(account: string, role?: string): void
  cancel(): void
  reopen(): void
}

export function useAwsSignIn(
  gateway: AwsSignInGateway,
  onSignedIn: (profile: string) => void,
): AwsSigningIn {
  const [view, setView] = useState<AwsSignInView | undefined>()
  const [busy, setBusy] = useState(false)
  const [lost, setLost] = useState(false)
  const [refused, setRefused] = useState<string | undefined>()
  const order = useRef({ asked: 0, shown: 0 })
  const live = useRef(true)
  const followed = useRef<number | undefined>(undefined)
  const toOpen = useRef<number | undefined>(undefined)
  const signedIn = useRef(onSignedIn)
  signedIn.current = onSignedIn

  const heard = useCallback(
    (next: AwsSignInView | undefined) => {
      setView(next)
      if (next === undefined) {
        if (followed.current !== undefined) setRefused(goneWords)
        followed.current = undefined
        return
      }
      if (awsSignInOpen(next)) followed.current = next.attempt
      if (next.url !== undefined && toOpen.current === next.attempt) {
        toOpen.current = undefined
        gateway.open(next.url)
      }
      if (
        next.step === "done" &&
        next.profile !== undefined &&
        followed.current === next.attempt
      ) {
        followed.current = undefined
        signedIn.current(next.profile)
      }
    },
    [gateway],
  )

  const ask = useCallback(
    async (
      run: () => Promise<AwsAnswer<AwsSignInView | undefined>>,
      name: "read" | "start" | "press",
    ): Promise<void> => {
      const asked = ++order.current.asked
      const answer = await run()
      if (!live.current || !laterAnswer(order.current.shown, asked)) return
      if (!answer.ok) {
        if (name === "read") {
          setLost(true)
          return
        }
        if (!overtaken.has(answer.refusal)) setRefused(refusalWords(answer.refusal))
        await ask(() => gateway.read(), "read")
        return
      }
      order.current.shown = asked
      setLost(false)
      if (name === "start" && answer.value !== undefined) {
        toOpen.current = answer.value.attempt
        followed.current = answer.value.attempt
      }
      heard(answer.value)
    },
    [gateway, heard],
  )

  useEffect(() => {
    live.current = true
    void ask(() => gateway.read(), "read")
    return () => {
      live.current = false
    }
  }, [ask, gateway])

  useVisibilityPoll({
    enabled: (awsSignInOpen(view) || lost) && !busy,
    intervalMs: view?.step === "opening" ? gateway.openingPollMs : gateway.pollMs,
    onPoll: () => ask(() => gateway.read(), "read"),
    mode: "after-settle",
    refreshOnFocus: true,
    refreshOnVisible: true,
  })

  async function press(
    run: () => Promise<AwsAnswer<AwsSignInView | undefined>>,
    name: "start" | "press",
  ) {
    if (busy) return
    setBusy(true)
    setRefused(undefined)
    await ask(run, name)
    if (live.current) setBusy(false)
  }

  return {
    view,
    open: awsSignInOpen(view),
    busy,
    lost,
    problem:
      refused ??
      (view !== undefined && order.current.asked > 1
        ? awsSignInFailure(view)
        : undefined),
    begin: (region, startUrl) =>
      void press(() => gateway.begin(region, startUrl), "start"),
    renew: (profile) => void press(() => gateway.renew(profile), "start"),
    choose: (account, role) => {
      if (view) void press(() => gateway.choose(view, account, role), "press")
    },
    cancel: () => {
      if (view) void press(() => gateway.cancel(view), "press")
    },
    reopen: () => {
      if (view?.url !== undefined) gateway.open(view.url)
    },
  }
}

export function AwsSignInStart({
  signing,
  regions,
  region,
  onRegion,
  disabled,
  takesFocus,
  company,
  onCompany,
}: {
  signing: AwsSigningIn
  regions: readonly AwsRegion[]
  region: string | undefined
  onRegion: (region: string) => void
  disabled: boolean
  takesFocus: boolean
  company: string | undefined
  onCompany: (address: string | undefined) => void
}) {
  const address = company?.trim()
  const off = disabled || signing.busy || region === undefined
  return (
    <form
      className="aws-start"
      data-aws-start={company === undefined ? "account" : "company"}
      onSubmit={(event) => {
        event.preventDefault()
        if (off || region === undefined) return
        if (address !== "") signing.begin(region, address)
      }}
    >
      {company !== undefined && (
        <AwsField
          label="Company sign-in address"
          note="Where your team opens AWS. Ask whoever runs AWS for it."
        >
          <Input
            value={company}
            placeholder="company.awsapps.com/start"
            autoComplete="off"
            spellCheck={false}
            autoFocus
            onChange={(event) => onCompany(event.target.value)}
            data-aws-field="start-url"
          />
        </AwsField>
      )}
      <div className="aws-start-row">
        <Button
          type="submit"
          variant="inverse"
          size="30"
          autoFocus={takesFocus && company === undefined}
          disabled={off || address === ""}
          data-aws-action="sign-in"
        >
          {signing.busy
            ? "Opening AWS…"
            : company === undefined
              ? "Sign in with AWS"
              : "Continue"}
        </Button>
        <Button
          type="button"
          variant="tinted"
          size="30"
          disabled={signing.busy}
          onClick={() => onCompany(company === undefined ? "" : undefined)}
          data-aws-action="company"
        >
          {company === undefined ? "Use a company sign-in" : "Use an AWS account"}
        </Button>
        <AwsRegionMenu
          regions={regions}
          region={region}
          onRegion={onRegion}
          disabled={disabled}
        />
      </div>
    </form>
  )
}

export function AwsRegionMenu({
  regions,
  region,
  onRegion,
  disabled,
}: {
  regions: readonly AwsRegion[]
  region: string | undefined
  onRegion: (region: string) => void
  disabled: boolean
}) {
  return (
    <span className="aws-region">
      <span className="devices-muted">Region</span>
      <ChoiceMenu
        label="Region"
        tone="quiet"
        value={region}
        options={regions.map(({ id, name }) => ({ id, label: name }))}
        onChange={onRegion}
        disabled={disabled}
        data-aws-field="region"
      />
    </span>
  )
}

export function AwsSignInPanel({ signing }: { signing: AwsSigningIn }) {
  const { view, busy } = signing
  const [typed, setTyped] = useState("")
  if (view === undefined) return null
  const cancel = (
    <Button
      variant="tinted"
      size="30"
      disabled={busy}
      onClick={signing.cancel}
      data-aws-action="cancel-sign-in"
    >
      Cancel
    </Button>
  )
  if (view.step === "account") {
    const accounts = view.accounts ?? []
    const filtered = accounts.length >= FILTERED_FROM
    const named = awsAccountsNamed(accounts, filtered ? typed : "")
    return (
      <>
        {filtered && (
          <Input
            value={typed}
            placeholder="Find an account"
            aria-label="Find an account"
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => setTyped(event.target.value)}
            data-aws-field="find-account"
          />
        )}
        {named.length === 0 ? (
          <p className="devices-muted">No account by that name.</p>
        ) : (
          <AwsRows
            label="AWS accounts"
            kind="account"
            disabled={busy}
            items={named.map(({ id, name }) => ({
              id,
              name,
              detail: id,
              mark: "account",
            }))}
            onPick={(account) => signing.choose(account)}
          />
        )}
        {view.truncated === true && (
          <p className="devices-muted aws-note">
            AWS lists more accounts than fit here. For another one, add it with the AWS
            CLI.
          </p>
        )}
        <div className="devices-actions">{cancel}</div>
      </>
    )
  }
  if (view.step === "role") {
    const account = view.account
    return (
      <>
        <AwsRows
          label="Roles"
          kind="role"
          disabled={busy}
          items={(view.roles ?? []).map((role) => ({
            id: role,
            name: role,
            mark: "role",
          }))}
          onPick={(role) => {
            if (account) signing.choose(account.id, role)
          }}
        />
        {view.truncated === true && (
          <p className="devices-muted aws-note">
            AWS lists more roles than fit here. For another one, add it with the AWS CLI.
          </p>
        )}
        <div className="devices-actions">{cancel}</div>
      </>
    )
  }
  if (view.step === "finishing")
    return <LoadingText className="aws-loading">Reading your account</LoadingText>
  return (
    <div className="devices-actions" data-aws-waiting>
      <Button
        variant="inverse"
        size="30"
        disabled={view.url === undefined}
        onClick={signing.reopen}
        data-aws-action="reopen"
      >
        Open AWS again
      </Button>
      {cancel}
    </div>
  )
}

export function awsSignInTitle(view: AwsSignInView): { title: string; says: string } {
  switch (view.step) {
    case "account":
      return {
        title: "Which account?",
        says: "Nessa sets itself up in the one you pick.",
      }
    case "role":
      return {
        title: "Which role?",
        says: `Pick one that can create resources in ${view.account?.name ?? "this account"}.`,
      }
    case "finishing":
      return { title: "Signing in to AWS", says: "This takes a few seconds." }
    case "opening":
      return { title: "Opening AWS", says: "Your browser opens in a moment." }
    default:
      return {
        title: "Finish in your browser",
        says: "AWS is open there. Allow Nessa, then come back.",
      }
  }
}
