import { useCallback, useEffect, useState } from "react"
import { CloudSourcesOf, type CloudSources } from "../../cloud"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import { signInsSeen } from "../adapters/sign-ins-seen"
import { named } from "../model/devices-view"
import { newSignIn } from "../model/new-sign-in"
import { CloudDevices } from "./cloud-devices-surface"
import { useCloudDevices } from "./use-cloud-devices"

const noticeKey = "new-sign-in"

export function NewSignInNotice({ sources }: { sources: CloudSources | undefined }) {
  return sources?.devices ? (
    <CloudSourcesOf sources={sources}>
      <Notice />
    </CloudSourcesOf>
  ) : null
}

function Notice() {
  const { value } = useCloudDevices("notice").heard
  const [seenUntil, setSeenUntil] = signInsSeen.usePreference()
  const [isOpen, setIsOpen] = useState(false)
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const close = useCallback(() => setIsOpen(false), [])
  const { label, signedInAt: at } = (value && newSignIn(named(value), seenUntil)) ?? {}
  useEffect(() => {
    if (at === undefined || label === undefined) return
    raise({
      key: noticeKey,
      title: `${label} signed in to your account`,
      body: "Not you? Sign it out.",
      seen: () => setSeenUntil(at),
      action: { label: "See devices", run: () => setIsOpen(true) },
    })
    return () => resolve(noticeKey)
  }, [at, label, raise, resolve, setSeenUntil])
  return isOpen ? <CloudDevices account="notice-devices" onClose={close} /> : null
}
