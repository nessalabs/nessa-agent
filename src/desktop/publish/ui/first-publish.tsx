import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { nameFault, type AddressOffer, type PublishOffer } from "../model/page"
import { firstAccess } from "../model/share"
import { AccessRow, SwitchRow } from "./access-rows"
import { AddressField, type AddressFault } from "./address-field"
import { SharingNote, isBusy, isMoving } from "./change-note"
import { FrameCancel, ShareFrame } from "./share-frame"
import { waitingForKey, useKeyFirst } from "../../account-key/ui/key-first"
import type { Sharing } from "./use-sharing"

type RefusedAddress = { readonly name: string; readonly fault: AddressFault }

function refusedAddress({ change }: Sharing): RefusedAddress | undefined {
  if (change.kind !== "refused") return undefined
  const { change: asked, refusal } = change
  const { kind } = refusal
  if (kind !== "address_taken" && kind !== "address_not_allowed") return undefined
  const fault = kind === "address_taken" ? "taken" : "not_allowed"
  if (asked.kind === "make_public") return { name: asked.name, fault }
  return asked.kind === "publish" && asked.to.access === "public"
    ? { name: asked.to.name, fault }
    : undefined
}

export function useAddress(sharing: Sharing, address: AddressOffer) {
  const [name, setName] = useState(address.suggested)
  const refused = refusedAddress(sharing)
  const fault = refused?.name === name ? refused.fault : nameFault(name, address.longest)
  return {
    field: { name, address, fault, onName: setName },
    good: fault === undefined,
    aboutAddress: refused !== undefined,
  }
}

export function FirstPublish({
  sharing,
  offer,
  onClose,
}: {
  sharing: Sharing
  offer: PublishOffer
  onClose: () => void
}) {
  const [access, setAccess] = useState(() => firstAccess(offer))
  const [together, setTogether] = useState(offer.rules.together)
  const { field, good, aboutAddress } = useAddress(sharing, offer.address)
  const isPublic = access === "public"
  const { artifact, version, name, kind, rules } = offer
  const publish = () =>
    sharing.send({
      kind: "publish",
      artifact,
      version,
      to: access === "public" ? { access, name: field.name } : { access },
      rules: { ...rules, together },
    })
  const keyFirst = useKeyFirst(artifact.gatewayId, publish)
  const busy = keyFirst.isAsking || isBusy(sharing)
  return (
    <ShareFrame
      title={`Publish ${name}`}
      onClose={onClose}
      footer={
        <>
          <FrameCancel sharing={sharing} onClick={onClose} />
          <Button
            variant="inverse"
            size="30"
            disabled={busy || (isPublic && !good)}
            onClick={isPublic ? publish : keyFirst.start}
          >
            {keyFirst.isAsking
              ? waitingForKey
              : isMoving(sharing)
                ? "Publishing…"
                : "Publish"}
          </Button>
        </>
      }
    >
      {isPublic ? (
        <AddressField {...field} disabled={busy} />
      ) : (
        <p className="publish-lead">
          {access === "link"
            ? "It gets a secret link. Anyone who has it can open it, without an account."
            : "It gets a private link. Only people you add can open it."}
        </p>
      )}
      <div className="publish-rows">
        <AccessRow kind={kind} access={access} disabled={busy} onAccess={setAccess} />
        {kind === "app" ? (
          <SwitchRow
            name="Use it together, live"
            on={together}
            disabled={busy}
            onChange={setTogether}
          />
        ) : null}
      </div>
      {kind === "app" ? (
        <p className="publish-note">People who open the app can also read its code.</p>
      ) : null}
      {aboutAddress ? null : <SharingNote sharing={sharing} />}
      {keyFirst.step}
    </ShareFrame>
  )
}
