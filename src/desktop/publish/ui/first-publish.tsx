import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import type { AddressOffer, PublishOffer } from "../model/page"
import { firstAccess } from "../model/share"
import { AccessRow, SwitchRow } from "./access-rows"
import { AddressField, addressFault } from "./address-field"
import { ChangeNote, isBusy, isMoving } from "./change-note"
import { FrameCancel, ShareFrame } from "./share-frame"
import type { Sharing } from "./use-sharing"

export function refusedAddress({ change }: Sharing): string | undefined {
  if (change.kind !== "refused" || change.refusal.kind !== "address_taken")
    return undefined
  const { change: asked } = change
  if (asked.kind === "make_public") return asked.name
  return asked.kind === "publish" && asked.to.access === "public"
    ? asked.to.name
    : undefined
}

export function useAddress(sharing: Sharing, address: AddressOffer) {
  const [name, setName] = useState(address.suggested)
  const taken = refusedAddress(sharing) === name
  return {
    field: { name, address, taken, onName: setName },
    good: addressFault(name, address, taken) === undefined,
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
  const { field, good } = useAddress(sharing, offer.address)
  const isPublic = access === "public"
  const busy = isBusy(sharing)
  const { artifact, version, name, kind, rules } = offer
  const publish = () =>
    sharing.send({
      kind: "publish",
      artifact,
      version,
      to: isPublic ? { access: "public", name: field.name } : { access: "private" },
      rules: { ...rules, together },
    })
  return (
    <ShareFrame
      title={`Publish ${name}`}
      onClose={onClose}
      footer={
        <>
          <FrameCancel onClick={onClose} />
          <Button
            variant="inverse"
            size="30"
            disabled={busy || (isPublic && !good)}
            onClick={publish}
          >
            {isMoving(sharing) ? "Publishing…" : "Publish"}
          </Button>
        </>
      }
    >
      {isPublic ? (
        <AddressField {...field} disabled={busy} />
      ) : (
        <p className="publish-lead">
          It gets a private link. Only people you add can open it.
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
      {field.taken ? null : (
        <ChangeNote
          change={sharing.change}
          onRetry={sharing.retry}
          onAside={sharing.dismiss}
        />
      )}
    </ShareFrame>
  )
}
