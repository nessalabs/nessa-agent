/**
 * "Add device › Cloud › AWS": set up a team gateway in the admin's own AWS
 * account (`docs/state/services/gateway/aws-team-gateway-setup.md`). The
 * gateway on this computer holds the one open setup and does every call to
 * AWS; this page shows the setup as the gateway last said it, sends the
 * admin's presses with the setup they were made on, and reads again while
 * the gateway is still working. Closing the page leaves the setup going.
 */
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { PageHeader } from "@nessa-ui/react/page-header"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import {
  AwsSetupErrorCode,
  AwsSignInCause,
  type AwsSetupView,
} from "@nessa/client/internal"
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import { useVisibilityPoll } from "../../../clock"
import { CloudFigure } from "../../clouds/ui/cloud-figure"
import { DesktopIcon } from "../../ui/icons"
import type {
  AwsAnswer,
  AwsProfiles,
  AwsSetupGateway,
} from "../adapters/aws-setup-gateway"
import {
  awsMoving,
  awsNamed,
  awsPage,
  awsParts,
  awsStopped,
  changesByPart,
  formToSend,
  hostOf,
  laterAnswer,
  partChangeWords,
  pointWords,
  profileToBegin,
  reviewWords,
  unread,
  untouchedParts,
  workRows,
  type AwsFormFields,
  type AwsPage,
  type AwsServedView,
  type Read,
} from "../model/aws-setup"
import { awsProfileDetail, awsRegionHere } from "../model/aws-sign-in"
import { AwsField } from "./aws-field"
import { awsProfileMark } from "./aws-marks"
import { AwsRows } from "./aws-row"
import {
  AwsRegionMenu,
  AwsSignInPanel,
  AwsSignInStart,
  awsSignInTitle,
  useAwsSignIn,
} from "./aws-sign-in"
import { BackButton } from "./back-button"
import "./aws-setup.css"

function refusalWords(refusal: AwsSetupErrorCode | undefined): string {
  switch (refusal) {
    case AwsSetupErrorCode.NotSupported:
      return "This gateway does not set up AWS. Use Nessa on your own computer."
    case AwsSetupErrorCode.AwsDenied:
      return "AWS refused this account. It may not be allowed to create resources."
    case AwsSetupErrorCode.AwsSignedOut:
      return "This sign-in has ended. Sign in again to go on."
    case AwsSetupErrorCode.AwsUnavailable:
      return "Nessa could not reach AWS. Check the connection and try again."
    case AwsSetupErrorCode.AwsRegionNeeded:
      return "This account names no region. Pick one."
    case AwsSetupErrorCode.AwsProfileUnknown:
      return "No profile of that name is in the AWS files."
    case AwsSetupErrorCode.AuditUnavailable:
      return "Nessa could not keep its record of this change, so it did not go on. Check the disk, then start the setup again."
    case AwsSetupErrorCode.AwsStackStuck:
      return "AWS is still finishing something on this stack. Try again in a few minutes."
    default:
      return "Nessa could not reach its gateway. Try again."
  }
}

const overtaken = new Set<string | undefined>([
  AwsSetupErrorCode.AwsSetupMovedOn,
  AwsSetupErrorCode.AwsSetupNotOpen,
])

type Press = "begin" | "plan" | "back" | "approve" | "remove" | "again" | "leave"

export function AwsSetup({
  gateway,
  onBack,
  onConnect,
}: {
  gateway: AwsSetupGateway
  onBack: () => void
  /** Join the team gateway at `address`, as any person on the team does. */
  onConnect: (address: string) => void
}) {
  const [setup, setSetup] = useState<Read<AwsSetupView | undefined>>(unread)
  const view = setup.state === "known" ? setup.value : undefined
  const [profiles, setProfiles] = useState<Read<AwsProfiles>>(unread)
  const [typed, setTyped] = useState("")
  const [tries, setTries] = useState({ profiles: 0, origin: 0 })
  const [lost, setLost] = useState(false)
  const [region, setRegion] = useState<string | undefined>()
  const [adding, setAdding] = useState(false)
  const [company, setCompany] = useState<string | undefined>()
  const [begun, setBegun] = useState<string | undefined>()
  const [placeless, setPlaceless] = useState<string | undefined>()
  const [ended, setEnded] = useState<string | undefined>()
  const [fields, setFields] = useState<AwsFormFields>({
    gatewayAddress: "",
    adminEmail: "",
  })
  const [pressed, setPressed] = useState<Press | undefined>()
  const [message, setMessage] = useState("")
  const [origin, setOrigin] = useState<Read<AwsServedView>>(unread)
  const order = useRef({ asked: 0, shown: 0 })
  const live = useRef(true)
  useEffect(() => {
    live.current = true
    return () => {
      live.current = false
    }
  }, [])

  const ask = useCallback(
    async (
      run: () => Promise<AwsAnswer<AwsSetupView | undefined>>,
      quiet: boolean,
      onRefused?: (refusal: AwsSetupErrorCode | undefined) => void,
    ): Promise<void> => {
      const asked = ++order.current.asked
      const answer = await run()
      if (!live.current || !laterAnswer(order.current.shown, asked)) return
      if (answer.ok) {
        order.current.shown = asked
        setSetup({ state: "known", value: answer.value })
        setLost(false)
        if (!quiet) setMessage("")
        return
      }
      if (quiet) {
        setLost(true)
        setSetup((was) =>
          was.state === "known" ? was : { state: "failed", refusal: answer.refusal },
        )
        return
      }
      onRefused?.(answer.refusal)
      if (!overtaken.has(answer.refusal)) setMessage(refusalWords(answer.refusal))
      if (answer.refusal === AwsSetupErrorCode.AwsProfileUnknown)
        setTries((was) => ({ ...was, profiles: was.profiles + 1 }))
      await ask(() => gateway.read(), true)
    },
    [gateway],
  )

  useEffect(() => {
    void ask(() => gateway.read(), true)
  }, [ask, gateway])

  const known = setup.state === "known"
  const page: AwsPage = awsPage(view)
  const moving = awsMoving(view)
  const stopped = awsStopped(view)
  const reading = known && (moving || lost) && pressed === undefined
  useVisibilityPoll({
    enabled: reading,
    intervalMs: gateway.pollMs,
    onPoll: () => ask(() => gateway.read(), true),
    mode: "after-settle",
  })

  const picking = known && (page === "profiles" || page === "looking")
  const profilesTry = tries.profiles
  useEffect(() => {
    if (!picking) return
    let wanted = true
    setProfiles(unread)
    void gateway.profiles().then((answer) => {
      if (!wanted) return
      if (!answer.ok) {
        setProfiles({ state: "failed", refusal: answer.refusal })
        return
      }
      setProfiles({ state: "known", value: answer.value })
    })
    return () => {
      wanted = false
    }
  }, [gateway, picking, profilesTry])

  const open = view?.setup
  const named = view !== undefined && awsNamed(view)
  const seen = useRef(view)
  seen.current = view
  const originTry = tries.origin
  useEffect(() => {
    setOrigin(unread)
    const of = seen.current
    if (!named || !of) return
    let wanted = true
    void gateway.served(of).then((answer) => {
      if (!wanted) return
      setOrigin(
        answer.ok
          ? { state: "known", value: answer.value }
          : { state: "failed", refusal: answer.refusal },
      )
    })
    return () => {
      wanted = false
    }
  }, [gateway, named, open, page, originTry])

  async function press(
    name: Press,
    run: () => Promise<AwsAnswer<AwsSetupView | undefined>>,
    onRefused?: (refusal: AwsSetupErrorCode | undefined) => void,
  ) {
    if (pressed) return
    setPressed(name)
    await ask(run, false, onRefused)
    if (live.current) setPressed(undefined)
  }

  function leave(seen: AwsSetupView) {
    void press("leave", async () => {
      const closed = await gateway.close(seen)
      return closed.ok ? { ok: true, value: undefined } : closed
    })
  }

  const listed = profiles.state === "known" ? profiles.value : undefined
  const regions = listed?.regions ?? []
  const here = region ?? awsRegionHere(gateway.signIn.timeZone, regions)
  const typedProfile = listed && profileToBegin(listed, undefined, typed)

  function begin(name: string) {
    const known = listed?.items.find((profile) => profile.name === name)
    const needs = known === undefined ? placeless === name : known.region === undefined
    const where = needs ? here : undefined
    setEnded(undefined)
    setBegun(name)
    void press(
      "begin",
      () => gateway.begin(name, where),
      (refusal) => {
        if (refusal === AwsSetupErrorCode.AwsSignedOut) setEnded(name)
        if (refusal === AwsSetupErrorCode.AwsRegionNeeded) setPlaceless(name)
      },
    )
  }

  const signing = useAwsSignIn(gateway.signIn, (profile) => {
    setAdding(false)
    setMessage("")
    setTries((was) => ({ ...was, profiles: was.profiles + 1 }))
    if (view === undefined) begin(profile)
    else if (signedOut && profile === view.profile)
      void press("again", () => gateway.again(view))
    else if (signedOut)
      setMessage(
        `You signed in as someone else, saved as ${profile}. This setup belongs to ${view.profile}.`,
      )
  })
  const unrecorded =
    signing.view?.cause === AwsSignInCause.NotRecorded ? signing.view.attempt : undefined
  useEffect(() => {
    if (unrecorded === undefined) return
    setTries((was) => ({ ...was, profiles: was.profiles + 1 }))
  }, [unrecorded])
  const signedOut = view?.trouble?.code === AwsSetupErrorCode.AwsSignedOut
  const renews = signedOut ? view?.profile : ended
  const signInAgain = renews !== undefined && (
    <Button
      variant="inverse"
      size="30"
      disabled={signing.busy || pressed !== undefined}
      onClick={() => signing.renew(renews)}
      data-aws-action="sign-in-again"
    >
      Sign in again
    </Button>
  )
  const form = formToSend(fields)
  const busy = pressed !== undefined
  const address =
    origin.state === "known" && origin.value.origin !== undefined
      ? hostOf(origin.value.origin)
      : undefined
  const pointing =
    origin.state === "known"
      ? pointWords(origin.value, page === "not-serving" ? "unanswered" : "waiting")
      : undefined
  const addressWords =
    address ??
    (origin.state === "unread"
      ? "Reading its address…"
      : origin.state === "failed"
        ? "Nessa could not read its address."
        : "The stack names no address yet.")
  const readAddress = origin.state !== "unread" && address === undefined && (
    <Button
      variant="tinted"
      size="30"
      onClick={() => setTries((was) => ({ ...was, origin: was.origin + 1 }))}
      data-aws-action="read-address"
    >
      Read the address again
    </Button>
  )

  const lookAgain = view && (
    <Button
      variant={signedOut ? "tinted" : "inverse"}
      size="30"
      disabled={busy}
      onClick={() => void press("again", () => gateway.again(view))}
      data-aws-action="again"
    >
      Look again
    </Button>
  )

  let body: ReactNode
  let after: ReactNode = null
  if (setup.state === "unread") {
    body = <LoadingText className="devices-loading">Reading the setup</LoadingText>
  } else if (setup.state === "failed") {
    body = (
      <>
        <Heading title="Nessa could not read the setup">
          {refusalWords(setup.refusal as AwsSetupErrorCode | undefined)}
        </Heading>
        {setup.refusal !== AwsSetupErrorCode.NotSupported && (
          <div className="devices-actions">
            <Button
              variant="inverse"
              size="30"
              onClick={() => {
                setSetup(unread)
                void ask(() => gateway.read(), true)
              }}
              data-aws-action="read"
            >
              Try again
            </Button>
          </div>
        )}
      </>
    )
  } else if (signing.open && signing.view) {
    const { title, says } = awsSignInTitle(signing.view)
    body = (
      <>
        <Heading title={title} marked>
          {says}
        </Heading>
        <AwsSignInPanel signing={signing} />
      </>
    )
  } else if (page === "profiles" || page === "looking") {
    const looking = (page === "looking" && !stopped) || pressed === "begin"
    const held = looking || stopped
    const picked = page === "looking" && view ? view.profile : begun
    const items = listed?.items ?? []
    const none = listed !== undefined && items.length === 0 && !listed.truncated
    const unplaced =
      placeless !== undefined || items.some((profile) => profile.region === undefined)
    const starts = (none || adding) && !held
    body = (
      <>
        <Heading title="Nessa on your AWS" marked>
          {none
            ? "Sign in, and Nessa sets itself up in your account. Nothing to install."
            : "Pick the account to set Nessa up in."}
        </Heading>
        {profiles.state === "unread" ? (
          <LoadingText className="aws-loading">Looking for your AWS accounts</LoadingText>
        ) : profiles.state === "failed" ? (
          <p role="alert" data-aws-profiles-unread>
            {profiles.refusal === undefined
              ? "Nessa could not read your AWS accounts."
              : refusalWords(profiles.refusal as AwsSetupErrorCode)}
          </p>
        ) : (
          !none && (
            <AwsRows
              label="AWS accounts on this computer"
              kind="profile"
              disabled={held || busy}
              items={items.map((profile) => ({
                id: profile.name,
                name: profile.name,
                detail: awsProfileDetail(profile, regions),
                mark: awsProfileMark(profile.kind),
                after:
                  looking && profile.name === picked ? (
                    <LoadingText className="aws-loading">Looking for Nessa</LoadingText>
                  ) : undefined,
              }))}
              onPick={begin}
            />
          )
        )}
        {listed?.truncated && (
          <AwsField
            label="Another account"
            note="More are in your AWS files than fit here. Type the name of one."
          >
            <span className="aws-typed">
              <Input
                value={typed}
                placeholder="profile name"
                autoComplete="off"
                spellCheck={false}
                disabled={held}
                onChange={(event) => setTyped(event.target.value)}
                data-aws-field="profile"
              />
              <Button
                variant="tinted"
                size="30"
                disabled={held || busy || typedProfile === undefined}
                onClick={() => typedProfile && begin(typedProfile.name)}
                data-aws-action="continue"
              >
                Continue
              </Button>
            </span>
          </AwsField>
        )}
        {starts && (
          <AwsSignInStart
            signing={signing}
            regions={regions}
            region={here}
            onRegion={setRegion}
            disabled={busy}
            takesFocus={adding}
            company={company}
            onCompany={setCompany}
          />
        )}
        <div className="devices-actions">
          {profiles.state === "failed" && (
            <Button
              variant="inverse"
              size="30"
              onClick={() => setTries((was) => ({ ...was, profiles: was.profiles + 1 }))}
              data-aws-action="read-profiles"
            >
              Try again
            </Button>
          )}
          {signInAgain}
          {stopped && lookAgain}
          {listed !== undefined && !none && !adding && !held && (
            <Button
              variant="tinted"
              size="30"
              disabled={busy}
              onClick={() => setAdding(true)}
              data-aws-action="add-account"
            >
              Add another account
            </Button>
          )}
          {unplaced && !starts && !held && (
            <AwsRegionMenu
              regions={regions}
              region={here}
              onRegion={setRegion}
              disabled={busy}
            />
          )}
          {page === "looking" && view && !stopped && (
            <Button
              variant="tinted"
              size="30"
              onClick={() => leave(view)}
              data-aws-action="stop"
            >
              Stop
            </Button>
          )}
          {page === "looking" && view && stopped && (
            <AnotherProfile disabled={busy} onPress={() => leave(view)} />
          )}
        </div>
      </>
    )
  } else if (!view) {
    body = null
  } else if (page === "foreign") {
    body = (
      <>
        <Heading title="Another stack is named Nessa here">
          {where(view)}. It has a stack named Nessa that Nessa didn’t make. Rename or
          remove it, or use another account.
        </Heading>
        <div className="devices-actions">
          <AnotherProfile disabled={busy} onPress={() => leave(view)} />
        </div>
      </>
    )
  } else if (page === "create") {
    const planning = (view.step === "planning" && !stopped) || pressed === "plan"
    const held = planning || stopped
    body = (
      <>
        <Heading title="Nessa isn’t in this account yet">
          {where(view)}. Nessa creates one stack named Nessa for all of this.
        </Heading>
        <form
          className="aws-form"
          onSubmit={(event) => {
            event.preventDefault()
            if (form && !stopped) void press("plan", () => gateway.plan(view, form))
          }}
        >
          <AwsField
            label="Gateway address"
            note="The address people reach the gateway at. You must own it."
          >
            <Input
              value={fields.gatewayAddress}
              placeholder="team.example.com"
              autoComplete="off"
              spellCheck={false}
              disabled={held}
              onChange={(event) =>
                setFields({ ...fields, gatewayAddress: event.target.value })
              }
              data-aws-field="gateway-address"
            />
          </AwsField>
          <AwsField
            label="Your email"
            note="You become the first admin and sign in with this."
          >
            <Input
              type="email"
              value={fields.adminEmail}
              placeholder="you@example.com"
              autoComplete="email"
              disabled={held}
              onChange={(event) =>
                setFields({ ...fields, adminEmail: event.target.value })
              }
              data-aws-field="admin-email"
            />
          </AwsField>
          <p className="devices-muted aws-note" data-aws-dns-note>
            Nessa adds the record if Route 53 holds the name, or tells you where to point
            it.
          </p>
          <p className="devices-muted aws-note">
            About $85 a month for 10 people. Data and keys are kept if the stack is
            deleted.
          </p>
          <div className="devices-actions">
            {stopped ? (
              <>
                {signInAgain}
                {lookAgain}
              </>
            ) : (
              <Button
                type="submit"
                variant="inverse"
                size="30"
                disabled={planning || busy || !form}
                data-aws-action="plan"
              >
                {planning ? "Asking AWS…" : "Review what is created"}
              </Button>
            )}
            {planning && (
              <LoadingText className="aws-loading">
                Asking AWS what this would create
              </LoadingText>
            )}
            {!planning && <AnotherProfile disabled={busy} onPress={() => leave(view)} />}
          </div>
        </form>
      </>
    )
    after = (
      <SettingsGroup surface="flat" title="What Nessa creates" data-aws-parts>
        {awsParts.map((part) => (
          <SettingsRow key={part.id} label={part.name} detail={part.detail} />
        ))}
      </SettingsGroup>
    )
  } else if (page === "update") {
    const planning = (view.step === "planning" && !stopped) || pressed === "plan"
    body = (
      <>
        <Heading title="Nessa is already in this account">
          {where(view)}. Nessa found its stack, so nothing new is created.
        </Heading>
        <SettingsGroup surface="flat">
          <SettingsRow label="Stack" detail={`Nessa · ${view.region}`} />
          <SettingsRow
            label="Gateway"
            detail={`${addressWords} · Nessa ${view.release} is out`}
          />
          <SettingsRow
            label="Sign-in"
            detail="Amazon Cognito, in your stack · invite only"
          />
        </SettingsGroup>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={address === undefined || busy}
            onClick={() => address !== undefined && onConnect(address)}
            data-aws-action="connect"
          >
            Connect
          </Button>
          {stopped && signInAgain}
          {stopped ? (
            <Button
              variant="tinted"
              size="30"
              disabled={busy}
              onClick={() => void press("again", () => gateway.again(view))}
              data-aws-action="again"
            >
              Look again
            </Button>
          ) : (
            <Button
              variant="tinted"
              size="30"
              disabled={planning || busy}
              onClick={() => void press("plan", () => gateway.plan(view))}
              data-aws-action="plan"
            >
              {planning ? "Asking AWS…" : `Update to ${view.release}…`}
            </Button>
          )}
          {readAddress}
          {planning && (
            <LoadingText className="aws-loading">
              Asking AWS what the update changes
            </LoadingText>
          )}
          {!planning && (
            <AnotherProfile plain disabled={busy} onPress={() => leave(view)} />
          )}
        </div>
      </>
    )
  } else if (page === "review") {
    const create = view.offer !== "update"
    const parts = changesByPart(view.changes)
    const untouched = create ? "" : untouchedParts(view.changes)
    body = (
      <>
        <Heading
          title={create ? "Create Nessa in this account" : `Update to ${view.release}`}
        >
          {reviewWords(create ? "create" : "update", view.changes, view.truncated)}
        </Heading>
        <SettingsGroup
          surface="flat"
          data-aws-changes
          footnote={
            view.truncated
              ? "AWS lists more changes than fit here. The AWS console shows them all under the Nessa stack’s change sets."
              : undefined
          }
        >
          {parts.length === 0 ? (
            <SettingsRow label="Nothing" detail="AWS found nothing to change." />
          ) : (
            parts.map((part) => (
              <SettingsRow
                key={part.id}
                label={part.name}
                detail={partChangeWords(part)}
                data-aws-part={part.id}
              />
            ))
          )}
          {untouched !== "" && !view.truncated && (
            <SettingsRow
              label="Everything else"
              detail={`${untouched}: left as they are.`}
              data-aws-untouched
            />
          )}
        </SettingsGroup>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={busy}
            onClick={() => void press("approve", () => gateway.approve(view))}
            data-aws-action="approve"
          >
            {create ? "Create" : "Update"}
          </Button>
          <Button
            variant="tinted"
            size="30"
            disabled={busy}
            onClick={() => void press("back", () => gateway.back(view))}
            data-aws-action="back"
          >
            Not now
          </Button>
        </div>
      </>
    )
  } else if (page === "working") {
    body = (
      <>
        <Heading title={stopped ? "The setup stopped" : "Setting up Nessa on AWS"}>
          {stopped
            ? "Nessa stopped where it was. AWS keeps whatever it had started. Look again to see where the account stands."
            : "You can close this page. It keeps going, and it is here when you come back."}
        </Heading>
        <SettingsGroup
          surface="flat"
          data-aws-work
          footnote={
            pointing !== undefined && !stopped ? (
              <span data-aws-point>{pointing}</span>
            ) : undefined
          }
        >
          {workRows(view).map((row) => (
            <SettingsRow
              key={row.id}
              className="aws-work-row"
              label={row.name}
              detail={row.detail}
              pending={row.state === "working" && !stopped}
              data-aws-work-row={row.id}
              data-state={row.state}
              control={
                row.state === "done" ? (
                  <span className="aws-done" role="img" aria-label="Done">
                    <DesktopIcon name="check" />
                  </span>
                ) : undefined
              }
            />
          ))}
        </SettingsGroup>
        {stopped && (
          <div className="devices-actions">
            {signInAgain}
            {lookAgain}
            <AnotherProfile disabled={busy} onPress={() => leave(view)} />
          </div>
        )}
      </>
    )
  } else if (page === "ready") {
    body = (
      <>
        <Heading title="Your team gateway is ready">
          Only people you invite can sign in.
        </Heading>
        <SettingsGroup surface="flat">
          <SettingsRow
            label="Address"
            detail={
              <span className={address && "devices-mono"} data-aws-address>
                {addressWords}
              </span>
            }
          />
          <SettingsRow
            label="Sign-in"
            detail="Amazon Cognito, in your stack · invite only"
          />
          <SettingsRow
            label="People"
            detail="You’re the first admin. Sign in with the one-time password AWS emailed you, then invite others from Team."
          />
        </SettingsGroup>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={address === undefined || busy}
            onClick={() => address !== undefined && onConnect(address)}
            data-aws-action="connect"
          >
            Connect
          </Button>
          {readAddress}
          <AnotherProfile disabled={busy} onPress={() => leave(view)} />
        </div>
      </>
    )
  } else if (page === "undone") {
    body = (
      <>
        <Heading title="AWS undid the change">
          The change didn’t finish. AWS rolled the account back.
        </Heading>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={busy}
            onClick={() => void press("again", () => gateway.again(view))}
            data-aws-action="again"
          >
            Look again
          </Button>
          <AnotherProfile disabled={busy} onPress={() => leave(view)} />
        </div>
      </>
    )
  } else if (page === "removable" || page === "removing") {
    const removing = (page === "removing" && !stopped) || pressed === "remove"
    body = (
      <>
        <Heading title="The first setup did not finish">
          AWS kept an empty Nessa stack. Remove it to start again; your data stays.
        </Heading>
        <div className="devices-actions">
          {stopped ? (
            <>
              {signInAgain}
              {lookAgain}
            </>
          ) : (
            <Button
              variant="inverse"
              size="30"
              disabled={removing || busy}
              onClick={() => void press("remove", () => gateway.remove(view))}
              data-aws-action="remove"
            >
              {removing ? "Removing…" : "Remove it"}
            </Button>
          )}
          {removing && (
            <LoadingText className="aws-loading">Removing the stack</LoadingText>
          )}
          {!removing && <AnotherProfile disabled={busy} onPress={() => leave(view)} />}
        </div>
      </>
    )
  } else {
    body = (
      <>
        <Heading title="The gateway is not answering yet">
          The stack is in place, but {address ?? "the gateway"} does not answer on Nessa{" "}
          {view.release}.{" "}
          <span data-aws-point>
            {pointing ??
              (origin.state === "failed"
                ? "Nessa could not read where its name should point."
                : "Its name can take a few minutes to reach everyone.")}
          </span>{" "}
          Then look again.
        </Heading>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={busy}
            onClick={() => void press("again", () => gateway.again(view))}
            data-aws-action="again"
          >
            Look again
          </Button>
          <AnotherProfile disabled={busy} onPress={() => leave(view)} />
        </div>
      </>
    )
  }

  const trouble = view?.trouble
  const troubleWords =
    trouble?.code === AwsSetupErrorCode.AuditUnavailable ||
    trouble?.code === AwsSetupErrorCode.AwsSignedOut
      ? refusalWords(trouble.code)
      : trouble?.message
  const shown = setup.state === "known" ? (signing.open ? "sign-in" : page) : setup.state
  const asks = signing.open && signing.view ? awsSignInTitle(signing.view).title : ""
  const drawn = `${shown} ${asks}`
  const scroller = useRef<HTMLDivElement>(null)
  const sheet = useRef<HTMLDivElement>(null)
  const opened = useRef(false)
  useEffect(() => {
    if (!opened.current) {
      opened.current = true
      return
    }
    if (scroller.current) scroller.current.scrollTop = 0
    const at = document.activeElement
    if (!at || at === document.body) sheet.current?.focus({ preventScroll: true })
  }, [drawn])
  return (
    <div
      ref={scroller}
      className="devices-page devices-add-page aws-setup"
      data-devices-page="add-aws"
      data-aws-page={shown === "unread" ? "reading" : shown}
      data-aws-step={view?.step}
    >
      <BackButton onBack={onBack} />
      <div className="aws-page" key={drawn} ref={sheet} tabIndex={-1}>
        {body}
      </div>
      <div className="aws-said" role="status">
        {troubleWords && <p data-aws-trouble>{troubleWords}</p>}
        {message && <p data-aws-message>{message}</p>}
        {signing.problem && !signing.open && (
          <p data-aws-sign-in-problem>{signing.problem}</p>
        )}
        {(lost || signing.lost) && known && (
          <p className="devices-muted" data-aws-lost>
            Nessa cannot reach its gateway. It keeps trying.
          </p>
        )}
      </div>
      {after}
    </div>
  )
}

function where(view: AwsSetupView): string {
  return `${view.profile} · ${view.region}`
}

function Heading({
  title,
  marked = false,
  children,
}: {
  title: string
  marked?: boolean
  children: ReactNode
}) {
  return (
    <div className="devices-heading">
      {marked && <CloudFigure cloud="aws" className="aws-heading-mark" />}
      <PageHeader title={title} />
      <p className="devices-muted">{children}</p>
    </div>
  )
}

function AnotherProfile({
  disabled,
  plain = false,
  onPress,
}: {
  disabled: boolean
  /** The third action of a row, after two that already carry weight. */
  plain?: boolean
  onPress: () => void
}) {
  return (
    <Button
      variant={plain ? "plain" : "tinted"}
      size="30"
      disabled={disabled}
      onClick={onPress}
      data-aws-action="another-profile"
    >
      Use another account
    </Button>
  )
}
