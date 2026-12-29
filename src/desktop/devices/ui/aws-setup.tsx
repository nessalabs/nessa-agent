import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { PageHeader } from "@nessa-ui/react/page-header"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import {
  AwsSetupErrorCode,
  AwsSignInCause,
  type AwsSetupSizes,
  type AwsSetupView,
} from "@nessa/client/internal"
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react"
import { useVisibilityPoll } from "../../../clock"
import { saveFile } from "../../../host"
import { CloudFigure } from "../../clouds/ui/cloud-figure"
import type {
  AwsAnswer,
  AwsProfiles,
  AwsSetupGateway,
} from "../adapters/aws-setup-gateway"
import {
  awsNamed,
  awsPage,
  changesByPart,
  formToSend,
  hostOf,
  laterAnswer,
  partChangeWords,
  pointWords,
  profileToBegin,
  reviewWords,
  signInDetails,
  signInWords,
  unread,
  untouchedParts,
  workWords,
  type AwsFormFields,
  type AwsPage,
  type AwsServedView,
  type Read,
} from "../model/aws-setup"
import { awsMoving, awsStopped } from "../model/aws-standing"
import { roundDollars, total } from "../model/aws-costs"
import { awsProgress } from "../model/aws-progress"
import { readStack, sameSizes, sizesOf, madeFor, type AwsStack } from "../model/aws-stack"
import { awsProfileDetail, awsRegionHere } from "../model/aws-sign-in"
import { AwsField } from "./aws-field"
import { awsProfileMark } from "./aws-marks"
import {
  AwsConfirm,
  AwsOffer,
  AwsPill,
  awsSizesOffered,
  useAwsEstimate,
} from "./aws-offer"
import { AwsProgressView, AwsWhy } from "./aws-progress"
import { AwsRows } from "./aws-row"
import {
  AwsRegionMenu,
  AwsSignInPanel,
  AwsSignInStart,
  awsSignInTitle,
  useAwsSignIn,
} from "./aws-sign-in"
import { settingsHeadingId } from "../../settings/ui/settings-controls"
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

const overtaken: ReadonlySet<string | undefined> = new Set([
  AwsSetupErrorCode.AwsSetupMovedOn,
  AwsSetupErrorCode.AwsSetupNotOpen,
])

type Onward = "look" | "retry" | "removed"

const passing: Readonly<Record<Onward, ReadonlySet<AwsSetupView["step"]>>> = {
  look: new Set(["looking"]),
  retry: new Set(["looking", "removable", "removing"]),
  removed: new Set(["looking", "removing"]),
}

const stackFile = "nessa-cloudformation.json"

type Press = "begin" | "plan" | "back" | "approve" | "remove" | "again" | "leave"

export interface AwsSetupProps {
  gateway: AwsSetupGateway
  onBack: () => void
  onConnect: (address: string) => void
}

export function AwsSetup({ gateway, onBack, onConnect }: AwsSetupProps) {
  const [setup, setSetup] = useState<Read<AwsSetupView | undefined>>(unread)
  const view = setup.state === "known" ? setup.value : undefined
  const [profiles, setProfiles] = useState<Read<AwsProfiles>>(unread)
  const [typed, setTyped] = useState("")
  const [tries, setTries] = useState({ profiles: 0, origin: 0, stack: 0 })
  const [lost, setLost] = useState(false)
  const [region, setRegion] = useState<string | undefined>()
  const [adding, setAdding] = useState(false)
  const [company, setCompany] = useState<string | undefined>()
  const [begun, setBegun] = useState<string | undefined>()
  const [placeless, setPlaceless] = useState<string | undefined>()
  const [ended, setEnded] = useState<string | undefined>()
  const [edits, setEdits] = useState<Partial<AwsFormFields>>({})
  const [picked, setPicked] = useState<AwsSetupSizes | undefined>()
  const [stack, setStack] = useState<Read<AwsStack>>(unread)
  const [onward, setOnward] = useState<Onward | undefined>()
  const [startedOver, setStartedOver] = useState<number | undefined>()
  const offerForm = useId()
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
  const staying =
    onward !== undefined &&
    view !== undefined &&
    view.trouble === undefined &&
    (pressed !== undefined || passing[onward].has(view.step))
  const page: AwsPage = staying ? "create" : awsPage(view)
  const moving = awsMoving(view)
  const stopped = awsStopped(view)
  const reading = known && (moving || lost) && pressed === undefined
  useVisibilityPoll({
    enabled: reading,
    intervalMs: gateway.pollMs,
    onPoll: () => ask(() => gateway.read(), true),
    mode: "after-settle",
  })

  const picking =
    known && (page === "profiles" || page === "looking" || page === "create")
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

  const creating = view?.offer === "create"
  const listsStack =
    known &&
    (page === "create" || (creating && (page === "working" || page === "undone")))
  const settledOn = view?.step === "planning" || view?.step === "shown"
  const wanted = (settledOn ? undefined : picked) ?? view?.form?.sizes
  const wantedKey = wanted && JSON.stringify(wanted)
  const stackTry = tries.stack
  useEffect(() => {
    if (!listsStack) return
    let wantedStill = true
    const sizes = wantedKey === undefined ? undefined : JSON.parse(wantedKey)
    void gateway.template(sizes as AwsSetupSizes | undefined).then((answer) => {
      if (!wantedStill) return
      const read = answer.ok ? readStack(answer.value) : undefined
      setStack(read ? { state: "known", value: read } : { state: "failed" })
    })
    return () => {
      wantedStill = false
    }
  }, [gateway, listsStack, wantedKey, stackTry])
  const signsIn = edits.signsIn ?? (view?.form?.signIn ? "company" : "aws")
  const enterpriseName = edits.enterpriseName ?? view?.form?.signIn?.enterpriseName ?? ""
  const offered: Read<AwsStack> =
    stack.state === "known"
      ? {
          state: "known",
          value: madeFor(stack.value, {
            company: signsIn === "company",
            enterprise: enterpriseName.trim() !== "",
          }),
        }
      : stack
  const file = offered.state === "known" ? offered.value : undefined
  const filed = file && sizesOf(file, awsSizesOffered)
  const sizes = wanted ?? filed
  const current = filed !== undefined && sizes !== undefined && sameSizes(filed, sizes)
  const { use, setUse, estimated } = useAwsEstimate(file, view?.region)
  const fields: AwsFormFields = {
    gatewayAddress: edits.gatewayAddress ?? view?.form?.gatewayAddress ?? "",
    adminEmail: edits.adminEmail ?? view?.form?.adminEmail ?? "",
    signsIn,
    issuer: edits.issuer ?? view?.form?.signIn?.issuer ?? "",
    clientId: edits.clientId ?? view?.form?.signIn?.clientId ?? "",
    enterpriseName,
  }
  const keepForm = () => {
    setEdits(fields)
    setPicked(sizes)
  }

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

  function goOn(
    next: Onward,
    name: Press,
    run: () => Promise<AwsAnswer<AwsSetupView | undefined>>,
  ) {
    if (pressed) return
    keepForm()
    setOnward(next)
    void press(name, run, () => setOnward(undefined))
  }

  function startOver(seen: AwsSetupView) {
    const removes = seen.step === "removable"
    setStartedOver(seen.setup)
    goOn(removes ? "removed" : "retry", removes ? "remove" : "again", () =>
      removes ? gateway.remove(seen) : gateway.again(seen),
    )
  }

  function moveTo(next: string) {
    if (!view) return
    goOn("look", "begin", () => gateway.begin(view.profile, next))
  }

  const onwards = useRef(goOn)
  onwards.current = goOn
  useEffect(() => {
    if (onward === undefined || pressed !== undefined) return
    if (!staying) setOnward(undefined)
    else if (view.step !== "removable") return
    else if (view.setup !== startedOver) setOnward(undefined)
    else onwards.current("removed", "remove", () => gateway.remove(view))
  }, [gateway, onward, pressed, staying, startedOver, view])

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
  const form = formToSend(fields, current ? sizes : undefined)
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
  const signIn = signInDetails(origin.state === "known" ? origin.value : undefined)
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

  const trouble = view?.trouble
  const troubleWords =
    trouble?.code === AwsSetupErrorCode.AuditUnavailable ||
    trouble?.code === AwsSetupErrorCode.AwsSignedOut
      ? refusalWords(trouble.code)
      : page === "undone" && view?.made.some(({ failure }) => failure)
        ? undefined
        : trouble?.message
  const told = page === "working" || page === "undone"

  const waiting =
    page !== "create" || stopped
      ? undefined
      : pressed === "plan" || view?.step === "planning"
        ? "Asking AWS"
        : staying
          ? "Looking at your account"
          : undefined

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
    const held = planning || stopped || staying || pressed === "begin"
    const asking = view.step === "shown"
    const shownSizes = view.form?.sizes
    body = (
      <>
        <Heading title="What Nessa creates" marked>
          Signed in to AWS as {view.profile}. Everything goes into this account, as one
          stack named Nessa.
        </Heading>
        <AwsOffer
          form={offerForm}
          fields={fields}
          onFields={setEdits}
          sizes={sizes}
          onSizes={setPicked}
          regions={regions}
          region={view.region}
          onRegion={moveTo}
          stack={offered}
          onReadStack={() => {
            setStack(unread)
            setTries((was) => ({ ...was, stack: was.stack + 1 }))
          }}
          estimated={estimated}
          use={use}
          onUse={setUse}
          held={held || asking}
          current={current}
          onCreate={() => {
            if (form && !held && !asking)
              void press("plan", () => gateway.plan(view, form))
          }}
          onSave={async (text) => {
            const bytes = new Blob([text], { type: "application/json" })
            await saveFile(bytes, stackFile).catch(() =>
              setMessage("Nessa could not save the file."),
            )
          }}
        />
      </>
    )
    after = (
      <AwsPill estimated={estimated}>
        <Button
          variant="tinted"
          size="30"
          disabled={busy || planning}
          onClick={() => leave(view)}
          data-aws-action="another-profile"
        >
          Not now
        </Button>
        {stopped ? (
          <>
            {signInAgain}
            {lookAgain}
          </>
        ) : (
          <Button
            type="submit"
            form={offerForm}
            variant="inverse"
            size="30"
            disabled={held || busy || !current}
            data-aws-action="plan"
          >
            Create
          </Button>
        )}
      </AwsPill>
    )
    if (asking)
      after = (
        <>
          {after}
          <AwsConfirm
            busy={busy}
            priced={current || stack.state === "failed"}
            rows={[
              { label: "Account", value: view.profile },
              {
                label: "Region",
                value: regions.find(({ id }) => id === view.region)?.name ?? view.region,
              },
              { label: "Sign-in", value: signInWords(view.form?.signIn?.issuer) },
              ...(view.form?.signIn?.enterpriseName
                ? [{ label: "Company", value: view.form.signIn.enterpriseName }]
                : []),
              ...(shownSizes
                ? [
                    { label: "Gateway", value: shownSizes.gateway },
                    {
                      label: "Database",
                      value: `${shownSizes.database}${shownSizes.twoZones ? ", two zones" : ""}`,
                    },
                  ]
                : []),
              {
                label: "Resources",
                value: `${view.changes.length}${view.truncated ? " or more" : ""}`,
              },
              ...(estimated && current
                ? [
                    {
                      label: "Estimated cost",
                      value: `${estimated.unpriced.length === 0 ? "About" : "Over"} ${roundDollars(total(estimated.costs))} a month*`,
                    },
                  ]
                : []),
            ]}
            onCreate={() => void press("approve", () => gateway.approve(view))}
            onCancel={() => goOn("look", "back", () => gateway.back(view))}
          />
        </>
      )
  } else if (page === "update") {
    const planning = (view.step === "planning" && !stopped) || pressed === "plan"
    body = (
      <>
        <Heading title="Nessa is already in this account">{where(view)}</Heading>
        <SettingsGroup surface="flat">
          <SettingsRow label="Stack" detail={`Nessa · ${view.region}`} />
          <SettingsRow
            label="Gateway"
            detail={`${addressWords} · Nessa ${view.release} is out`}
          />
          <SettingsRow label="Sign-in" detail={signIn.how} />
        </SettingsGroup>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={address === undefined || busy}
            onClick={() => address !== undefined && onConnect(address)}
            data-aws-action="connect"
          >
            Connect…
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
    const parts = changesByPart(view.changes)
    const untouched = untouchedParts(view.changes)
    body = (
      <>
        <Heading title={`Update to ${view.release}`}>
          {reviewWords(view.changes, view.truncated)}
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
            Update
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
  } else if (page === "working" || page === "undone") {
    const progress = awsProgress(view, creating ? file : undefined)
    const { title, says } = workWords(view, {
      undoing: progress.undoing,
      left: progress.kept.length + progress.notRemoved.length > 0,
    })
    body = (
      <>
        <Heading title={title}>{says}</Heading>
        {pointing !== undefined && !stopped && page === "working" && (
          <p className="devices-muted" data-aws-point>
            {pointing}
          </p>
        )}
        {troubleWords && (
          <p className="aws-why" role="alert" data-aws-trouble>
            {troubleWords}
          </p>
        )}
        <AwsWhy progress={progress} />
        {(stopped || page === "undone") && (
          <div className="devices-actions">
            {stopped && signInAgain}
            {page === "undone" && creating ? (
              <Button
                variant="inverse"
                size="30"
                disabled={busy}
                onClick={() => startOver(view)}
                data-aws-action="start-over"
              >
                Try again
              </Button>
            ) : (
              lookAgain
            )}
            <AnotherProfile disabled={busy} onPress={() => leave(view)} />
          </div>
        )}
        {progress.total > 0 && (
          <AwsProgressView progress={progress} offer={view.offer} moving={moving} />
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
          <SettingsRow label="Sign-in" detail={signIn.how} />
          <SettingsRow label="People" detail={signIn.first} />
        </SettingsGroup>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={address === undefined || busy}
            onClick={() => address !== undefined && onConnect(address)}
            data-aws-action="connect"
          >
            Connect…
          </Button>
          {readAddress}
          <AnotherProfile disabled={busy} onPress={() => leave(view)} />
        </div>
      </>
    )
  } else if (page === "removable" || page === "removing") {
    const removing = (page === "removing" && !stopped) || pressed === "remove"
    const progress = awsProgress(view, undefined)
    const remains = progress.kept.length + progress.notRemoved.length > 0
    body = (
      <>
        <Heading title="The first setup did not finish">
          {remains
            ? "AWS kept what is named here. Remove the stack to start again; what AWS kept stays."
            : "AWS kept an empty Nessa stack. Remove it to start again; your data stays."}
        </Heading>
        <AwsWhy progress={progress} />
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
              onClick={() => startOver(view)}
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
        <Heading title="Nessa is not ready yet">
          The stack is in place, but Nessa {view.release} has not answered at{" "}
          {address ?? "its address"} yet.{" "}
          {view.form?.signIn?.enterpriseName !== undefined && (
            <span data-aws-enterprise-waiting>
              The company server on the same machine may still be starting.{" "}
            </span>
          )}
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

  const shown = setup.state === "known" ? (signing.open ? "sign-in" : page) : setup.state
  const asks = signing.open && signing.view ? awsSignInTitle(signing.view).title : ""
  const drawn = `${shown} ${asks}`
  const scroller = useRef<HTMLDivElement>(null)
  const sheet = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const scrolled = scroller.current?.closest(".settings-scroll")
    if (scrolled) scrolled.scrollTop = 0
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
      <BackButton to="Teams" onBack={onBack} />
      <div className="aws-page" key={drawn} ref={sheet} tabIndex={-1}>
        {body}
      </div>
      <div className="aws-said" role="status">
        {troubleWords && !told && !busy && <p data-aws-trouble>{troubleWords}</p>}
        {waiting !== undefined && <LoadingText>{waiting}</LoadingText>}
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
  return `${view.profile}, ${view.region}`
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
      <PageHeader title={title} titleProps={{ id: settingsHeadingId }} />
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
