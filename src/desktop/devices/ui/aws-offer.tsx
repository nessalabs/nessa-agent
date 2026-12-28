import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { ProportionBar } from "@nessa-ui/react/proportion-bar"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import {
  AwsDatabaseSize,
  AwsGatewaySize,
  type AwsRegion,
  type AwsSetupSizes,
} from "@nessa/client/internal"
import { useId, useRef, useState, type ReactNode } from "react"
import { ChoiceMenu } from "../../ui/choice-menu"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import { copyIcon, useCopy } from "../../ui/use-copy"
import {
  dollars,
  estimate,
  firstUse,
  FREE_TRAFFIC_GB,
  HOURS_A_MONTH,
  monthly,
  pricesIn,
  pricesRead,
  total,
  type AwsEstimate,
  type AwsUse,
} from "../model/aws-costs"
import {
  isMicrosoft,
  returnAddresses,
  signInWords,
  type AwsFormFields,
  type Read,
} from "../model/aws-setup"
import { awsGroups, sizeWords, type AwsStack } from "../model/aws-stack"
import { AwsCount } from "./aws-count"
import { AwsField } from "./aws-field"
import { awsHue } from "./aws-resource-tile"
import { AwsResources } from "./aws-resources"

export const awsSizesOffered = {
  gateway: Object.values(AwsGatewaySize),
  database: Object.values(AwsDatabaseSize),
} as const

const zones = [
  { id: "one", label: "One zone" },
  { id: "two", label: "Two zones, with a standby" },
] as const

const signsInWith = [
  { id: "aws", label: signInWords(undefined) },
  { id: "company", label: "Your company’s sign-in" },
] as const

export function useAwsEstimate(stack: AwsStack | undefined, region: string | undefined) {
  const [use, setUse] = useState<AwsUse>(firstUse)
  const estimated =
    stack && region !== undefined ? estimate(stack, pricesIn(region), use) : undefined
  return { use, setUse, estimated }
}

function Setting({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="aws-setting">
      <span>{label}</span>
      {children}
    </div>
  )
}

function Cost({ estimated }: { estimated: AwsEstimate }) {
  const [told, setTold] = useState(false)
  const note = useId()
  const read = new Date(`${pricesRead}T12:00:00`).toLocaleDateString("en-US", {
    month: "long",
    year: "numeric",
  })
  return (
    <div className="aws-cost">
      <p className="aws-total">
        <span data-aws-total>{monthly(estimated)}</span>
        <span className="devices-muted">a month</span>
        <button
          type="button"
          className="aws-star"
          aria-label="About this estimate"
          aria-expanded={told}
          aria-controls={told ? note : undefined}
          onClick={() => setTold(!told)}
        >
          *
        </button>
      </p>
      {told && (
        <div className="aws-cost-note" id={note}>
          <p>
            An estimate from AWS’s public price list, read {read}. Your bill can differ.
          </p>
          <p>
            What always runs counts {HOURS_A_MONTH} hours a month. Everything is at list
            prices, with no discounts or free trial.
          </p>
          <p>
            Left out, usually small: tax, requests to S3 and the keys, logs, backups
            larger than the database, the disks of chats’ servers, and the few minutes of
            the server that makes their image.
          </p>
        </div>
      )}
      {estimated.unpriced.length > 0 && (
        <p className="devices-muted" data-aws-unpriced>
          AWS lists no price here for: {estimated.unpriced.join(", ").toLowerCase()}. It
          isn’t in the total. Pick another{" "}
          {estimated.otherSizes ? "size or region" : "region"}.
        </p>
      )}
      <ProportionBar
        segments={awsGroups.map(({ id, name, hue }) => ({
          id,
          label: name,
          value: total(estimated.costs.filter(({ group }) => group === id)),
          color: awsHue(hue),
        }))}
        formatValue={dollars}
      />
    </div>
  )
}

export function AwsOffer({
  form,
  fields,
  onFields,
  sizes,
  onSizes,
  regions,
  region,
  onRegion,
  stack,
  onReadStack,
  estimated,
  use,
  onUse,
  held,
  current,
  onCreate,
  onSave,
}: {
  form: string
  fields: AwsFormFields
  onFields: (fields: AwsFormFields) => void
  sizes: AwsSetupSizes | undefined
  onSizes: (sizes: AwsSetupSizes) => void
  regions: readonly AwsRegion[]
  region: string | undefined
  onRegion: (region: string) => void
  stack: Read<AwsStack>
  onReadStack: () => void
  estimated: AwsEstimate | undefined
  use: AwsUse
  onUse: (use: AwsUse) => void
  held: boolean
  current: boolean
  onCreate: () => void
  onSave: (text: string) => Promise<void>
}) {
  const known = stack.state === "known" ? stack.value : undefined
  return (
    <>
      {estimated && <Cost estimated={estimated} />}
      {known && !estimated && (
        <p className="devices-muted" data-aws-no-prices>
          Nessa has no AWS prices for this region, so it can’t estimate the cost.
        </p>
      )}
      {stack.state === "unread" && (
        <LoadingText className="aws-loading">Reading what gets created</LoadingText>
      )}
      <form
        id={form}
        className="aws-form"
        onSubmit={(event) => {
          event.preventDefault()
          const blank = [...event.currentTarget.elements].find(
            (each) =>
              each instanceof HTMLInputElement &&
              each.dataset.optional === undefined &&
              each.value.trim() === "",
          )
          if (blank instanceof HTMLInputElement) blank.focus()
          else onCreate()
        }}
      >
        <AwsField label="Gateway address" note="Where people reach it. You must own it.">
          <Input
            value={fields.gatewayAddress}
            placeholder="team.example.com"
            autoComplete="off"
            spellCheck={false}
            disabled={held}
            onChange={(event) =>
              onFields({ ...fields, gatewayAddress: event.target.value })
            }
            data-aws-field="gateway-address"
          />
        </AwsField>
        <AwsField label="Your email" note="You become the first admin.">
          <Input
            type="email"
            value={fields.adminEmail}
            placeholder="you@example.com"
            autoComplete="email"
            disabled={held}
            onChange={(event) => onFields({ ...fields, adminEmail: event.target.value })}
            data-aws-field="admin-email"
          />
        </AwsField>
        <Setting label="Sign-in">
          <ChoiceMenu
            label="Sign-in"
            tone="quiet"
            align="end"
            value={fields.signsIn}
            options={signsInWith}
            onChange={(signsIn) => onFields({ ...fields, signsIn })}
            disabled={held}
            data-aws-field="signs-in"
          />
        </Setting>
        {fields.signsIn === "company" && (
          <CompanyFields fields={fields} onFields={onFields} held={held} />
        )}
      </form>
      {stack.state === "failed" && (
        <div className="devices-actions" data-aws-stack-unread>
          <p>Nessa could not read what gets created.</p>
          <Button
            variant="tinted"
            size="30"
            onClick={onReadStack}
            data-aws-action="read-stack"
          >
            Try again
          </Button>
        </div>
      )}
      {known && sizes && (
        <div className="aws-settings">
          <section>
            <h2>
              Setup <small>Changes what gets created</small>
            </h2>
            <Setting label="Region">
              <ChoiceMenu
                label="Region"
                tone="quiet"
                align="end"
                value={region}
                options={regions.map(({ id, name }) => ({ id, label: name }))}
                placeholder={region}
                onChange={onRegion}
                disabled={held || regions.length === 0}
                data-aws-field="region"
              />
            </Setting>
            <Setting label="Gateway size">
              <ChoiceMenu
                label="Gateway size"
                tone="quiet"
                align="end"
                value={sizes.gateway}
                options={awsSizesOffered.gateway.map((id) => ({
                  id,
                  label: sizeWords(id),
                }))}
                onChange={(gateway) => onSizes({ ...sizes, gateway })}
                disabled={held}
                data-aws-field="gateway-size"
              />
            </Setting>
            <Setting label="Database size">
              <ChoiceMenu
                label="Database size"
                tone="quiet"
                align="end"
                value={sizes.database}
                options={awsSizesOffered.database.map((id) => ({
                  id,
                  label: sizeWords(id),
                }))}
                onChange={(database) => onSizes({ ...sizes, database })}
                disabled={held}
                data-aws-field="database-size"
              />
            </Setting>
            <Setting label="Database copies">
              <ChoiceMenu
                label="Database copies"
                tone="quiet"
                align="end"
                value={sizes.twoZones ? "two" : "one"}
                options={zones}
                onChange={(zone) => onSizes({ ...sizes, twoZones: zone === "two" })}
                disabled={held}
                data-aws-field="database-zones"
              />
            </Setting>
          </section>
          {estimated && (
            <section>
              <h2>
                Use <small>Only for the estimate</small>
              </h2>
              <Setting label="Sandbox chats">
                <AwsCount
                  label="Sandbox chats"
                  unit="h"
                  field="sandbox-hours"
                  value={use.sandboxHours}
                  onChange={(sandboxHours) => onUse({ ...use, sandboxHours })}
                />
              </Setting>
              <Setting label="Files stored">
                <AwsCount
                  label="Files stored"
                  unit="GB"
                  field="files"
                  value={use.files}
                  onChange={(files) => onUse({ ...use, files })}
                />
              </Setting>
              <Setting label="Traffic out">
                <AwsCount
                  label="Traffic out"
                  unit="GB"
                  field="traffic"
                  value={use.traffic}
                  onChange={(traffic) => onUse({ ...use, traffic })}
                />
              </Setting>
              <p className="devices-muted aws-note">
                Each chat that runs in a sandbox has a server of its own, paid for while
                it runs. The first {FREE_TRAFFIC_GB} GB of traffic a month are free.
              </p>
            </section>
          )}
        </div>
      )}
      {known && (
        <section className="aws-resources">
          <header>
            <h2>
              Resources <small>{known.resources.length}</small>
            </h2>
            <SaveStack text={known.text} current={current} onSave={onSave} />
          </header>
          {fields.signsIn === "company" && (
            <p className="devices-muted aws-note">
              To use the file yourself, fill in its <code>IdentityIssuer</code> and{" "}
              <code>IdentityClientId</code>.
            </p>
          )}
          <AwsResources stack={known} costs={estimated?.costs} />
        </section>
      )}
    </>
  )
}

function CompanyFields({
  fields,
  onFields,
  held,
}: {
  fields: AwsFormFields
  onFields: (fields: AwsFormFields) => void
  held: boolean
}) {
  const addresses = returnAddresses(fields.gatewayAddress)
  return (
    <>
      <div className="aws-cost-note aws-returns" data-aws-returns>
        {addresses.length === 0 ? (
          <p>Type the gateway address to see what to set up in your sign-in.</p>
        ) : (
          <>
            <p>
              In Okta, Microsoft or similar, add an app without a secret, with these
              return addresses:
            </p>
            <ul>
              {addresses.map((address) => (
                <ReturnAddress key={address} address={address} />
              ))}
            </ul>
          </>
        )}
      </div>
      <AwsField label="Sign-in address" note="Where your company signs in.">
        <Input
          value={fields.issuer}
          placeholder="https://company.okta.com"
          autoComplete="off"
          spellCheck={false}
          disabled={held}
          onChange={(event) => onFields({ ...fields, issuer: event.target.value })}
          data-aws-field="issuer"
        />
      </AwsField>
      <AwsField label="Client ID" note="From the app you added.">
        <Input
          value={fields.clientId}
          placeholder="0oa1b2c3d4"
          autoComplete="off"
          spellCheck={false}
          disabled={held}
          onChange={(event) => onFields({ ...fields, clientId: event.target.value })}
          data-aws-field="client-id"
        />
      </AwsField>
      {isMicrosoft(fields.issuer) && (
        <p className="devices-muted aws-note" data-aws-microsoft>
          In Microsoft, add the optional claims <code>email</code> and{" "}
          <code>xms_edov</code> to the app’s ID token.
        </p>
      )}
      <AwsField label="Enterprise name" note="Optional. Lets other organizations join.">
        <Input
          value={fields.enterpriseName}
          autoComplete="off"
          disabled={held}
          onChange={(event) =>
            onFields({ ...fields, enterpriseName: event.target.value })
          }
          data-optional=""
          data-aws-field="enterprise-name"
        />
      </AwsField>
    </>
  )
}

function ReturnAddress({ address }: { address: string }) {
  const copying = useCopy(address)
  return (
    <li>
      <span className="devices-mono">{address}</span>
      {copying && (
        <IconButton
          icon={copyIcon(copying.said)}
          label={copying.said === "copied" ? "Copied" : `Copy ${address}`}
          size="sm"
          tone="faint"
          onClick={copying.copy}
        />
      )}
    </li>
  )
}

function SaveStack({
  text,
  current,
  onSave,
}: {
  text: string
  current: boolean
  onSave: (text: string) => Promise<void>
}) {
  const [saving, setSaving] = useState(false)
  return (
    <Button
      variant="tinted"
      size="30"
      disabled={saving || !current}
      onClick={() => {
        setSaving(true)
        void onSave(text).finally(() => setSaving(false))
      }}
      data-aws-action="save-stack"
    >
      <DesktopIcon name="downloads" size={16} />
      CloudFormation
    </Button>
  )
}

export function AwsPill({
  estimated,
  children,
}: {
  estimated: AwsEstimate | undefined
  children: ReactNode
}) {
  return (
    <div className="aws-float">
      <div className="aws-pill" data-aws-pill>
        {estimated && (
          <span className="aws-pill-cost">
            <b>{monthly(estimated)}</b> a month*
          </span>
        )}
        {children}
      </div>
    </div>
  )
}

export function AwsConfirm({
  rows,
  busy,
  priced,
  onCreate,
  onCancel,
}: {
  rows: readonly { readonly label: string; readonly value: string }[]
  busy: boolean
  priced: boolean
  onCreate: () => void
  onCancel: () => void
}) {
  const cancel = useRef<HTMLButtonElement>(null)
  return (
    <Dialog
      open
      size="sm"
      title="Create this in your AWS account?"
      description="AWS starts charging you once it’s running. The cost is an estimate from AWS’s public prices."
      initialFocus={cancel}
      onOpenChange={(open) => {
        if (!open && !busy) onCancel()
      }}
      data-aws-confirm=""
      footer={
        <>
          <Button
            ref={cancel}
            variant="tinted"
            size="30"
            disabled={busy}
            onClick={onCancel}
            data-aws-action="back"
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={busy || !priced}
            onClick={onCreate}
            data-aws-action="approve"
          >
            Create
          </Button>
        </>
      }
    >
      <SettingsGroup surface="flat">
        {rows.map(({ label, value }) => (
          <SettingsRow
            key={label}
            label={label}
            control={<span className="aws-confirm-value">{value}</span>}
          />
        ))}
      </SettingsGroup>
    </Dialog>
  )
}
