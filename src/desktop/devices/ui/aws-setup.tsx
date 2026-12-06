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
import { AwsSetupErrorCode, type AwsProfile, type AwsSetupView } from "@nessa/client"
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react"
import type { AwsAnswer, AwsSetupGateway } from "../adapters/aws-setup-gateway"
import {
  awsMoving,
  awsPage,
  awsParts,
  changesByPart,
  formToSend,
  laterAnswer,
  partChangeWords,
  profileDetail,
  takesAway,
  workRows,
  type AwsFormFields,
  type AwsPage,
} from "../model/aws-setup"
import { BackButton } from "./back-button"
import "./aws-setup.css"

function refusalWords(refusal: AwsSetupErrorCode | undefined): string {
  switch (refusal) {
    case AwsSetupErrorCode.AwsSetupUnavailable:
      return "This gateway does not set up AWS. Use Nessa on your own computer."
    case AwsSetupErrorCode.AwsDenied:
      return "AWS refused this profile. Sign in to it again, then try again."
    case AwsSetupErrorCode.AwsUnavailable:
      return "Nessa could not reach AWS. Check the connection and try again."
    case AwsSetupErrorCode.AwsRegionNeeded:
      return "This profile names no region. Enter one, such as us-west-2."
    case AwsSetupErrorCode.AwsProfileUnknown:
      return "That profile is no longer in the AWS files."
    case AwsSetupErrorCode.AwsAuditUnavailable:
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

const check = (
  <svg
    viewBox="0 0 16 16"
    width="14"
    height="14"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.8"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    <path d="m3.5 8.5 3 3 6-7" />
  </svg>
)

type Press = "begin" | "plan" | "back" | "approve" | "remove" | "again" | "leave"

export function AwsSetup({
  gateway,
  onBack,
  onConnect,
}: {
  gateway: AwsSetupGateway
  onBack: () => void
  /** Join the team gateway at `origin`, as any person on the team does. */
  onConnect: (origin: string) => void
}) {
  const [view, setView] = useState<AwsSetupView | undefined>()
  const [loaded, setLoaded] = useState(false)
  const [profiles, setProfiles] = useState<readonly AwsProfile[] | undefined>()
  const [chosen, setChosen] = useState<string | undefined>()
  const [region, setRegion] = useState("")
  const [fields, setFields] = useState<AwsFormFields>({
    gatewayAddress: "",
    hostedZoneId: "",
    adminEmail: "",
  })
  const [pressed, setPressed] = useState<Press | undefined>()
  const [message, setMessage] = useState("")
  const [origin, setOrigin] = useState<string | undefined>()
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
    ): Promise<void> => {
      const asked = ++order.current.asked
      const answer = await run()
      if (!live.current || !laterAnswer(order.current.shown, asked)) return
      order.current.shown = asked
      if (answer.ok) {
        setView(answer.value)
        setLoaded(true)
        if (!quiet) setMessage("")
        return
      }
      if (overtaken.has(answer.refusal)) {
        await ask(() => gateway.read(), true)
        return
      }
      if (!quiet) {
        setLoaded(true)
        setMessage(refusalWords(answer.refusal))
      }
    },
    [gateway],
  )

  useEffect(() => {
    void ask(() => gateway.read(), false)
  }, [ask, gateway])

  const page: AwsPage = awsPage(view)
  const moving = awsMoving(view)
  useEffect(() => {
    if (!moving) return
    const timer = window.setInterval(
      () => void ask(() => gateway.read(), true),
      gateway.pollMs,
    )
    return () => window.clearInterval(timer)
  }, [ask, gateway, moving])

  const picking = loaded && (page === "profiles" || page === "looking")
  useEffect(() => {
    if (!picking || profiles !== undefined) return
    let wanted = true
    void gateway.profiles().then((answer) => {
      if (!wanted) return
      if (!answer.ok) {
        setProfiles([])
        setMessage(refusalWords(answer.refusal))
        return
      }
      setProfiles(answer.value.profiles)
      setChosen(
        (last) =>
          last ??
          answer.value.profiles.find((profile) => profile.name === "default")?.name ??
          answer.value.profiles[0]?.name,
      )
    })
    return () => {
      wanted = false
    }
  }, [gateway, picking, profiles])

  const setup = view?.setup
  const named = page === "ready" || page === "update" || page === "not-serving"
  const seen = useRef(view)
  seen.current = view
  useEffect(() => {
    setOrigin(undefined)
    const open = seen.current
    if (!named || !open) return
    let wanted = true
    void gateway.origin(open).then((answer) => {
      if (wanted && answer.ok) setOrigin(answer.value)
    })
    return () => {
      wanted = false
    }
  }, [gateway, named, setup, page])

  async function press(
    name: Press,
    run: () => Promise<AwsAnswer<AwsSetupView | undefined>>,
  ) {
    if (pressed) return
    setPressed(name)
    await ask(run, false)
    if (live.current) setPressed(undefined)
  }

  function leave(seen: AwsSetupView) {
    void press("leave", async () => {
      const closed = await gateway.close(seen)
      return closed.ok ? { ok: true, value: undefined } : closed
    })
  }

  const chosenProfile = profiles?.find((profile) => profile.name === chosen)
  const needsRegion = chosenProfile !== undefined && chosenProfile.region === undefined
  const form = formToSend(fields)
  const busy = pressed !== undefined
  const host = origin === undefined ? undefined : new URL(origin).host

  let body: ReactNode
  if (!loaded) {
    body = <LoadingText className="devices-loading">Reading the setup</LoadingText>
  } else if (page === "profiles" || page === "looking") {
    const looking = page === "looking" || pressed === "begin"
    body = (
      <>
        <Heading title="Set up Nessa on AWS">
          Pick the AWS profile to set it up with. Nessa uses it only to create or update
          the stack. The gateway then runs under its own role.
        </Heading>
        {profiles === undefined ? (
          <LoadingText>Reading your AWS profiles</LoadingText>
        ) : profiles.length === 0 ? (
          <p className="devices-muted" data-aws-empty>
            No AWS profiles are on this computer yet. Add one with the AWS command line
            tool (aws configure sso), then come back.
          </p>
        ) : (
          <ProfileList
            profiles={profiles}
            chosen={chosen}
            disabled={looking}
            onChoose={setChosen}
          />
        )}
        {needsRegion && (
          <Field label="Region" note="This profile names none.">
            <Input
              value={region}
              placeholder="us-west-2"
              autoComplete="off"
              spellCheck={false}
              disabled={looking}
              onChange={(event) => setRegion(event.target.value)}
              data-aws-field="region"
            />
          </Field>
        )}
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={looking || !chosenProfile || (needsRegion && region.trim() === "")}
            onClick={() => {
              if (!chosenProfile) return
              const where = needsRegion ? region.trim() : undefined
              void press("begin", () => gateway.begin(chosenProfile.name, where))
            }}
            data-aws-action="continue"
          >
            {looking ? "Checking…" : "Continue"}
          </Button>
          {looking && <LoadingText>Looking for Nessa in this account</LoadingText>}
          {page === "looking" && view && (
            <Button
              variant="plain"
              size="30"
              onClick={() => leave(view)}
              data-aws-action="stop"
            >
              Stop
            </Button>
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
          {where(view)}. A stack named Nessa is in this account, and Nessa did not make
          it, so Nessa leaves it alone. Rename or remove that stack, or use another
          account.
        </Heading>
        <div className="devices-actions">
          <AnotherProfile disabled={busy} onPress={() => leave(view)} />
        </div>
      </>
    )
  } else if (page === "create") {
    const planning = view.step === "planning" || pressed === "plan"
    body = (
      <>
        <Heading title="Nessa isn’t in this account yet">
          {where(view)}. Nessa will create one stack named Nessa that holds everything
          below.
        </Heading>
        <SettingsGroup surface="flat" data-aws-parts>
          {awsParts.map((part) => (
            <SettingsRow key={part.id} label={part.name} detail={part.detail} />
          ))}
        </SettingsGroup>
        <form
          className="aws-form"
          onSubmit={(event) => {
            event.preventDefault()
            if (form) void press("plan", () => gateway.plan(view, form))
          }}
        >
          <Field
            label="Gateway address"
            note="The name people reach the gateway at. It must be a name you own."
          >
            <Input
              value={fields.gatewayAddress}
              placeholder="team.example.com"
              autoComplete="off"
              spellCheck={false}
              disabled={planning}
              onChange={(event) =>
                setFields({ ...fields, gatewayAddress: event.target.value })
              }
              data-aws-field="gateway-address"
            />
          </Field>
          <Field
            label="Route 53 zone ID"
            note="Optional. With it, Nessa adds the name’s record. Without it, you point the name at the gateway yourself."
          >
            <Input
              value={fields.hostedZoneId}
              placeholder="Z0123456789ABC"
              autoComplete="off"
              spellCheck={false}
              disabled={planning}
              onChange={(event) =>
                setFields({ ...fields, hostedZoneId: event.target.value })
              }
              data-aws-field="hosted-zone"
            />
          </Field>
          <Field
            label="Your email"
            note="You become the first admin and sign in with this."
          >
            <Input
              type="email"
              value={fields.adminEmail}
              placeholder="you@example.com"
              autoComplete="email"
              disabled={planning}
              onChange={(event) =>
                setFields({ ...fields, adminEmail: event.target.value })
              }
              data-aws-field="admin-email"
            />
          </Field>
          <p className="devices-muted aws-note">
            About $85 a month for 10 people. Database, files and keys are kept if the
            stack is ever deleted.
          </p>
          <div className="devices-actions">
            <Button
              type="submit"
              variant="inverse"
              size="30"
              disabled={planning || busy || !form}
              data-aws-action="plan"
            >
              {planning ? "Asking AWS…" : "Review what is created"}
            </Button>
            {planning && <LoadingText>Asking AWS what this would create</LoadingText>}
            {!planning && <AnotherProfile disabled={busy} onPress={() => leave(view)} />}
          </div>
        </form>
      </>
    )
  } else if (page === "update") {
    const planning = view.step === "planning" || pressed === "plan"
    body = (
      <>
        <Heading title="Nessa is already in this account">
          {where(view)}. Nessa found its stack, so nothing new is created.
        </Heading>
        <SettingsGroup surface="flat">
          <SettingsRow label="Stack" detail={`Nessa · ${view.region}`} />
          <SettingsRow
            label="Gateway"
            detail={`${host ?? "Reading its address…"} · Nessa ${view.release} is out`}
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
            disabled={origin === undefined || busy}
            onClick={() => origin !== undefined && onConnect(origin)}
            data-aws-action="connect"
          >
            Connect
          </Button>
          <Button
            variant="tinted"
            size="30"
            disabled={planning || busy}
            onClick={() => void press("plan", () => gateway.plan(view))}
            data-aws-action="plan"
          >
            {planning ? "Asking AWS…" : `Update to ${view.release}…`}
          </Button>
          {planning && <LoadingText>Asking AWS what the update changes</LoadingText>}
          {!planning && <AnotherProfile disabled={busy} onPress={() => leave(view)} />}
        </div>
      </>
    )
  } else if (page === "review") {
    const create = view.offer !== "update"
    const parts = changesByPart(view.changes)
    const careful = takesAway(view.changes)
    body = (
      <>
        <Heading
          title={create ? "Create Nessa in this account" : `Update to ${view.release}`}
        >
          {create
            ? "This is everything AWS will create. Nothing that is already in the account is touched."
            : careful
              ? "This is everything the update changes in your account. Some parts are replaced or removed: read them before you go on."
              : "This is everything the update changes in your account. Nothing is deleted or replaced."}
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
            variant="plain"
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
        <Heading title="Setting up Nessa on AWS">
          You can close this page. It keeps going, and it is here when you come back.
        </Heading>
        <SettingsGroup surface="flat" data-aws-work>
          {workRows(view).map((row) => (
            <SettingsRow
              key={row.id}
              className="aws-work-row"
              label={row.name}
              detail={row.detail}
              pending={row.state === "working"}
              data-aws-work-row={row.id}
              data-state={row.state}
              control={
                row.state === "done" ? (
                  <span className="aws-done" role="img" aria-label="Done">
                    {check}
                  </span>
                ) : undefined
              }
            />
          ))}
        </SettingsGroup>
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
              <span className="devices-mono" data-aws-address>
                {host ?? "Reading its address…"}
              </span>
            }
          />
          <SettingsRow
            label="Sign-in"
            detail="Amazon Cognito, in your stack · invite only"
          />
          <SettingsRow
            label="People"
            detail="You are the first admin: AWS emailed you a one-time password. Connect and sign in with it, then invite the others from the Team page."
          />
        </SettingsGroup>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={origin === undefined || busy}
            onClick={() => origin !== undefined && onConnect(origin)}
            data-aws-action="connect"
          >
            Connect
          </Button>
          <AnotherProfile disabled={busy} onPress={() => leave(view)} />
        </div>
      </>
    )
  } else if (page === "undone") {
    body = (
      <>
        <Heading title="AWS undid the change">
          The change did not finish, and AWS put the account back as it was.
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
    const removing = page === "removing" || pressed === "remove"
    body = (
      <>
        <Heading title="The first setup did not finish">
          AWS kept an empty stack named Nessa. Remove it to start again. The database,
          files and keys AWS keeps on purpose stay in the account.
        </Heading>
        <div className="devices-actions">
          <Button
            variant="inverse"
            size="30"
            disabled={removing || busy}
            onClick={() => void press("remove", () => gateway.remove(view))}
            data-aws-action="remove"
          >
            {removing ? "Removing…" : "Remove it"}
          </Button>
          {removing && <LoadingText>Removing the stack</LoadingText>}
          {!removing && <AnotherProfile disabled={busy} onPress={() => leave(view)} />}
        </div>
      </>
    )
  } else {
    body = (
      <>
        <Heading title="The gateway is not answering yet">
          The stack is in place, but {host ?? "the gateway"} does not answer on Nessa{" "}
          {view.release}. If its name is not in Route 53, point it at the
          GatewayPublicAddress output of the Nessa stack, then look again.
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
  const said =
    message ||
    (trouble?.code === AwsSetupErrorCode.AwsAuditUnavailable
      ? refusalWords(AwsSetupErrorCode.AwsAuditUnavailable)
      : trouble?.message)
  return (
    <div
      className="devices-page devices-add-page aws-setup"
      data-devices-page="add-aws"
      data-aws-page={loaded ? page : "reading"}
      data-aws-step={view?.step}
    >
      <BackButton onBack={onBack} />
      <div className="aws-page" key={loaded ? page : "reading"}>
        {body}
      </div>
      {said && (
        <p className="devices-muted aws-said" role="status" data-aws-message>
          {said}
        </p>
      )}
    </div>
  )
}

function where(view: AwsSetupView): string {
  return `Profile ${view.profile} · ${view.region}`
}

function Heading({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="devices-heading">
      <PageHeader title={title} />
      <p className="devices-muted">{children}</p>
    </div>
  )
}

function AnotherProfile({
  disabled,
  onPress,
}: {
  disabled: boolean
  onPress: () => void
}) {
  return (
    <Button
      variant="plain"
      size="30"
      disabled={disabled}
      onClick={onPress}
      data-aws-action="another-profile"
    >
      Use another profile
    </Button>
  )
}

function Field({
  label,
  note,
  children,
}: {
  label: string
  note: string
  children: ReactNode
}) {
  return (
    <label className="aws-field">
      <span className="aws-field-label">{label}</span>
      {children}
      <span className="devices-muted aws-field-note">{note}</span>
    </label>
  )
}

function ProfileList({
  profiles,
  chosen,
  disabled,
  onChoose,
}: {
  profiles: readonly AwsProfile[]
  chosen: string | undefined
  disabled: boolean
  onChoose: (name: string) => void
}) {
  const name = useId()
  return (
    <SettingsGroup
      surface="flat"
      title="Profiles on this computer"
      footnote="Read from your AWS config files. Nessa never stores AWS keys."
      role="radiogroup"
    >
      {profiles.map((profile) => (
        <label
          key={profile.name}
          className="aws-profile"
          data-aws-profile={profile.name}
          data-chosen={profile.name === chosen || undefined}
        >
          <input
            type="radio"
            className="aws-profile-radio"
            name={name}
            checked={profile.name === chosen}
            disabled={disabled}
            onChange={() => onChoose(profile.name)}
          />
          <span className="aws-profile-words">
            <span className="devices-mono aws-profile-name">{profile.name}</span>
            <span className="devices-muted aws-profile-detail">
              {profileDetail(profile)}
            </span>
          </span>
          <span className="aws-profile-check">{check}</span>
        </label>
      ))}
    </SettingsGroup>
  )
}
