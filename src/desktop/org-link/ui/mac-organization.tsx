import { useCallback, useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { useTeamRead } from "../../teams/ui/use-team-read"
import {
  linkMac,
  supportsOrgAttestation,
  type OrgLinkPorts,
} from "../application/link-mac"
import { fingerprint, macLinkView, type OrganizationFacts } from "../model/mac-link"
import { sentences } from "../../settings/model/linked-device-words"
import { linkRefusalText } from "./refusal-text"
import { useMacLinkStatus, useOrgLink } from "./org-link-context"
import "./org-link.css"

/** The organizations the window is signed in to, each named by its own gateway. */
function useOrganizations(ports: OrgLinkPorts): readonly OrganizationFacts[] {
  const [signedIn, setSignedIn] = useState(() => ports.organizations())
  useEffect(() => {
    setSignedIn(ports.organizations())
    return ports.onOrganizations(() => setSignedIn(ports.organizations()))
  }, [ports])
  const key = signedIn.map((each) => each.gatewayId).join(" ")
  const load = useCallback(
    () =>
      Promise.all(
        signedIn.map(async ({ gatewayId }) => {
          try {
            const organization = await ports.organization(gatewayId)
            if (!supportsOrgAttestation(organization)) return []
            const keys = await organization.org.keys()
            return [
              {
                gatewayId,
                organizationId: keys.organizationId,
                name: keys.organizationName,
                keys: keys.items,
                ...(keys.relay === undefined ? {} : { relay: keys.relay }),
              },
            ]
          } catch {
            return []
          }
        }),
      ).then((each) => each.flat()),
    [ports, signedIn],
  )
  const [read] = useTeamRead(load, `organizations ${key}`)
  return read.kind === "read" ? read.value : []
}

type Asking =
  | { readonly kind: "link"; readonly organization: OrganizationFacts }
  | { readonly kind: "unlink"; readonly name: string }

function possessive(name: string): string {
  return name.endsWith("s") ? `${name}'` : `${name}'s`
}

/**
 * This Mac's organization: whether the Mac is linked, as the Mac says, and
 * the way to link it to an organization the window is signed in to, or to
 * unlink it. Shown only once the window is signed in to an organization or
 * the Mac holds a link.
 */
export function MacOrganization() {
  const orgLink = useOrgLink()
  if (!orgLink) return null
  return <MacOrganizationRows ports={orgLink.ports} kept={() => orgLink.keeper.ask()} />
}

function MacOrganizationRows({ ports, kept }: { ports: OrgLinkPorts; kept: () => void }) {
  const organizations = useOrganizations(ports)
  const { status, reread } = useMacLinkStatus()
  const statusRef = useRef(status)
  statusRef.current = status
  useEffect(() => {
    if (statusRef.current === undefined) reread()
  }, [reread])
  const view = macLinkView(status, organizations)
  const [asking, setAsking] = useState<Asking>()
  const [sending, setSending] = useState(false)
  const [why, setWhy] = useState<string | null>(null)
  if (view.kind === "reading") return null
  if (view.kind !== "linked" && view.organizations.length === 0) return null
  const act = async (change: () => Promise<unknown>) => {
    setSending(true)
    setWhy(null)
    try {
      await change()
      setAsking(undefined)
    } catch (error) {
      setWhy(linkRefusalText(error))
    } finally {
      setSending(false)
      reread()
      kept()
    }
  }
  const close = (open: boolean) => {
    if (!open && !sending) {
      setAsking(undefined)
      setWhy(null)
    }
  }
  return (
    <section className="org-link" data-mac-organization={view.kind}>
      <SettingsGroup title="Organization">
        {view.kind === "linked" ? (
          <SettingsRow
            label={view.name}
            detail={`Shares from this Mac reach people in ${view.name}`}
            control={
              <Button
                variant="ghost"
                size="30"
                data-mac-organization-action="unlink"
                onClick={() => setAsking({ kind: "unlink", name: view.name })}
              >
                Unlink
              </Button>
            }
          />
        ) : view.kind === "off" ? (
          view.organizations.map((organization) => (
            <SettingsRow
              key={organization.gatewayId}
              label="Not linked"
              detail={sentences.linkingForOrganization(organization.name)}
            />
          ))
        ) : (
          view.organizations.map((organization) => (
            <SettingsRow
              key={organization.gatewayId}
              label="Not linked"
              detail={`Link it to share chats here with people in ${organization.name}`}
              control={
                <Button
                  variant="ghost"
                  size="30"
                  data-mac-organization-action="link"
                  data-organization={organization.organizationId}
                  onClick={() => setAsking({ kind: "link", organization })}
                >
                  {`Link to ${organization.name}…`}
                </Button>
              }
            />
          ))
        )}
      </SettingsGroup>
      {asking?.kind === "link" ? (
        <Dialog
          open
          size="sm"
          title={`Link this Mac to ${asking.organization.name}?`}
          className="org-link-dialog"
          onOpenChange={close}
          footer={
            <>
              <Button
                variant="tinted"
                size="30"
                disabled={sending}
                onClick={() => close(false)}
              >
                Cancel
              </Button>
              <Button
                variant="inverse"
                size="30"
                disabled={sending}
                data-mac-organization-confirm="link"
                onClick={() =>
                  void act(() => linkMac(ports, asking.organization.gatewayId))
                }
              >
                Link
              </Button>
            </>
          }
        >
          <p className="org-link-lede">
            {`People in ${asking.organization.name} can then open the chats you share with them from this Mac, through ${possessive(asking.organization.name)} relay. Your chats stay on this Mac. ${asking.organization.name} only keeps a pointer to each share.`}
          </p>
          <SettingsGroup className="org-link-facts">
            <SettingsRow
              label="Organization"
              control={<span className="org-link-value">{asking.organization.name}</span>}
            />
            <SettingsRow
              label="Organization key"
              control={
                <span className="org-link-value org-link-key">
                  {fingerprint(asking.organization.keys[0] ?? "")}
                </span>
              }
            />
            <SettingsRow
              label="Relay"
              control={
                <span className="org-link-value">
                  {asking.organization.relay ?? "None"}
                </span>
              }
            />
          </SettingsGroup>
          {why ? (
            <p className="org-link-why" role="alert">
              {why}
            </p>
          ) : null}
        </Dialog>
      ) : null}
      {asking?.kind === "unlink" ? (
        <Dialog
          open
          size="sm"
          title={`Unlink this Mac from ${asking.name}?`}
          className="org-link-dialog"
          onOpenChange={close}
          footer={
            <>
              <Button
                variant="tinted"
                size="30"
                disabled={sending}
                onClick={() => close(false)}
              >
                Cancel
              </Button>
              <Button
                variant="inverse"
                size="30"
                disabled={sending}
                data-mac-organization-confirm="unlink"
                onClick={() => void act(async () => (await ports.mac()).org.unlink())}
              >
                Unlink
              </Button>
            </>
          }
        >
          <p className="org-link-lede">
            {`Every chat you shared from this Mac with people in ${asking.name} stops being shared, and their open chats close.`}
          </p>
          {why ? (
            <p className="org-link-why" role="alert">
              {why}
            </p>
          ) : null}
        </Dialog>
      ) : null}
    </section>
  )
}
