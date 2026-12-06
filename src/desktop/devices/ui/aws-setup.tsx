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
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import { RadioList } from "../../teams/ui/radio-list"
import { DesktopIcon } from "../../ui/icons"
import type { AwsAnswer, AwsSetupGateway } from "../adapters/aws-setup-gateway"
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
  profileDetail,
  profileToBegin,
  type AwsProfileList,
  reviewWords,
  unread,
  untouchedParts,
  workRows,
  type AwsFormFields,
  type AwsPage,
  type AwsServedView,
  type Read,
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
      return "No profile of that name is in the AWS files."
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
  const [profiles, setProfiles] = useState<Read<AwsProfileList<AwsProfile>>>(unread)
  const [typed, setTyped] = useState("")
  const [tries, setTries] = useState({ profiles: 0, origin: 0 })
  const [lost, setLost] = useState(false)
  const [chosen, setChosen] = useState<string | undefined>()
  const [region, setRegion] = useState("")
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
  useEffect(() => {
    if (!reading) return
    let wanted = true
    let timer: number | undefined
    const next = () => {
      timer = window.setTimeout(() => {
        void ask(() => gateway.read(), true).then(() => {
          if (wanted) next()
        })
      }, gateway.pollMs)
    }
    next()
    return () => {
      wanted = false
      window.clearTimeout(timer)
    }
  }, [ask, gateway, reading])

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
      const list = answer.value.profiles
      setProfiles({
        state: "known",
        value: { profiles: list, whole: !answer.value.truncated },
      })
      setChosen((last) =>
        last !== undefined && list.some((profile) => profile.name === last)
          ? last
          : (list.find((profile) => profile.name === "default")?.name ?? list[0]?.name),
      )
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

  const listed = profiles.state === "known" ? profiles.value : undefined
  const beginsWith =
    listed &&
    profileToBegin(listed, page === "looking" && view ? view.profile : chosen, typed)
  const picked = page === "looking" && view ? view.profile : beginsWith?.name
  const unlisted = beginsWith !== undefined && beginsWith.listed === undefined
  const needsRegion =
    beginsWith !== undefined &&
    (beginsWith.listed === undefined || beginsWith.listed.region === undefined)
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
      variant="inverse"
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
        {setup.refusal !== AwsSetupErrorCode.AwsSetupUnavailable && (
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
  } else if (page === "profiles" || page === "looking") {
    const looking = (page === "looking" && !stopped) || pressed === "begin"
    const held = looking || stopped
    body = (
      <>
        <Heading title="Set up Nessa on AWS">
          Pick the AWS profile to set it up with. Nessa uses it only to create or update
          the stack. The gateway then runs under its own role.
        </Heading>
        {profiles.state === "unread" ? (
          <LoadingText className="aws-loading">Reading your AWS profiles</LoadingText>
        ) : profiles.state === "failed" ? (
          <p role="alert" data-aws-profiles-unread>
            Nessa could not read your AWS profiles.
            {profiles.refusal !== undefined &&
              ` ${refusalWords(profiles.refusal as AwsSetupErrorCode)}`}
          </p>
        ) : profiles.value.profiles.length === 0 && profiles.value.whole ? (
          <p className="devices-muted" data-aws-empty>
            No AWS profiles are on this computer yet. Add one with the AWS command line
            tool (aws configure sso), then come back.
          </p>
        ) : (
          <>
            <ProfileList
              profiles={profiles.value.profiles}
              chosen={picked}
              disabled={held}
              onChoose={(name) => {
                setTyped("")
                setChosen(name)
              }}
            />
            {!profiles.value.whole && (
              <Field
                label="Another profile"
                note="This computer has more profiles than fit in this list. Type the name of one that is not shown."
              >
                <Input
                  value={typed}
                  placeholder="profile name"
                  autoComplete="off"
                  spellCheck={false}
                  disabled={held}
                  onChange={(event) => setTyped(event.target.value)}
                  data-aws-field="profile"
                />
              </Field>
            )}
          </>
        )}
        {needsRegion && (
          <Field
            label="Region"
            note={
              unlisted
                ? "Leave it empty to use the region the profile names."
                : "This profile names none."
            }
          >
            <Input
              value={page === "looking" && view ? view.region : region}
              placeholder="us-west-2"
              autoComplete="off"
              spellCheck={false}
              disabled={held}
              onChange={(event) => setRegion(event.target.value)}
              data-aws-field="region"
            />
          </Field>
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
          {stopped && lookAgain}
          {!stopped && (
            <Button
              variant={profiles.state === "failed" ? "tinted" : "inverse"}
              size="30"
              disabled={
                looking ||
                !beginsWith ||
                (needsRegion && !unlisted && region.trim() === "")
              }
              onClick={() => {
                if (!beginsWith) return
                const where =
                  needsRegion && region.trim() !== "" ? region.trim() : undefined
                void press("begin", () => gateway.begin(beginsWith.name, where))
              }}
              data-aws-action="continue"
            >
              {looking ? "Checking…" : "Continue"}
            </Button>
          )}
          {looking && (
            <LoadingText className="aws-loading">
              Looking for Nessa in this account
            </LoadingText>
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
    const planning = (view.step === "planning" && !stopped) || pressed === "plan"
    const held = planning || stopped
    body = (
      <>
        <Heading title="Nessa isn’t in this account yet">
          {where(view)}. Nessa will create one stack named Nessa that holds everything
          below.
        </Heading>
        <form
          className="aws-form"
          onSubmit={(event) => {
            event.preventDefault()
            if (form && !stopped) void press("plan", () => gateway.plan(view, form))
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
              disabled={held}
              onChange={(event) =>
                setFields({ ...fields, gatewayAddress: event.target.value })
              }
              data-aws-field="gateway-address"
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
              disabled={held}
              onChange={(event) =>
                setFields({ ...fields, adminEmail: event.target.value })
              }
              data-aws-field="admin-email"
            />
          </Field>
          <p className="devices-muted aws-note" data-aws-dns-note>
            If Route 53 in this account holds the name, Nessa adds its record. If not,
            Nessa tells you where to point it.
          </p>
          <p className="devices-muted aws-note">
            About $85 a month for 10 people. Database, files and keys are kept if the
            stack is ever deleted.
          </p>
          <div className="devices-actions">
            {stopped ? (
              lookAgain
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
            detail="You are the first admin: AWS emailed you a one-time password. Connect and sign in with it, then invite the others from the Team page."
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
    const removing = (page === "removing" && !stopped) || pressed === "remove"
    body = (
      <>
        <Heading title="The first setup did not finish">
          AWS kept an empty stack named Nessa. Remove it to start again. The database,
          files and keys AWS keeps on purpose stay in the account.
        </Heading>
        <div className="devices-actions">
          {stopped ? (
            lookAgain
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
    trouble?.code === AwsSetupErrorCode.AwsAuditUnavailable
      ? refusalWords(AwsSetupErrorCode.AwsAuditUnavailable)
      : trouble?.message
  const shown = setup.state === "known" ? page : setup.state
  const sheet = useRef<HTMLDivElement>(null)
  const opened = useRef(false)
  useEffect(() => {
    if (!opened.current) {
      opened.current = true
      return
    }
    const at = document.activeElement
    if (!at || at === document.body) sheet.current?.focus()
  }, [shown])
  return (
    <div
      className="devices-page devices-add-page aws-setup"
      data-devices-page="add-aws"
      data-aws-page={shown === "unread" ? "reading" : shown}
      data-aws-step={view?.step}
    >
      <BackButton onBack={onBack} />
      <div className="aws-page" key={shown} ref={sheet} tabIndex={-1}>
        {body}
      </div>
      <div className="aws-said" role="status">
        {troubleWords && <p data-aws-trouble>{troubleWords}</p>}
        {message && <p data-aws-message>{message}</p>}
        {lost && known && (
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
  return (
    <div className="aws-profiles">
      <RadioList
        flat
        label="Profiles on this computer"
        disabled={disabled}
        items={profiles.map((profile) => ({
          key: profile.name,
          checked: profile.name === chosen,
          onPick: () => onChoose(profile.name),
          content: (
            <span className="aws-profile-words" data-aws-profile={profile.name}>
              <span className="devices-mono aws-profile-name">{profile.name}</span>
              <span className="devices-muted aws-profile-detail">
                {profileDetail(profile)}
              </span>
            </span>
          ),
        }))}
      />
      <p className="devices-muted aws-note">
        Profiles on this computer, read from your AWS config files. Nessa never stores AWS
        keys.
      </p>
    </div>
  )
}
