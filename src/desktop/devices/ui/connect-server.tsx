import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { DialogAlert } from "../../ui/dialog-alert"
import type { GatewayRegistryPort } from "../../workspace"
import { attempts } from "./attempts"

function keepEscape(event: KeyboardEvent) {
  if (event.key === "Escape") event.stopPropagation()
}

export function ConnectServer({
  registry,
  open,
  onClose,
  onConnected,
}: {
  registry: GatewayRegistryPort
  open: boolean
  onClose: () => void
  onConnected: () => void
}) {
  const [label, setLabel] = useState("")
  const [url, setUrl] = useState("")
  const [credential, setCredential] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [tracker] = useState(attempts)
  const submittingRef = useRef(false)
  const nameRef = useRef<HTMLInputElement>(null)
  const ids = {
    form: useId(),
    name: useId(),
    url: useId(),
    credential: useId(),
  }

  useEffect(
    () => () => {
      tracker.end()
      submittingRef.current = false
    },
    [tracker],
  )

  const clear = () => {
    setLabel("")
    setUrl("")
    setCredential("")
    setError(null)
  }

  const close = () => {
    if (submittingRef.current) return
    clear()
    onClose()
  }

  const canConnect =
    !busy && label.trim() !== "" && url.trim() !== "" && credential.trim() !== ""

  const submit = async () => {
    if (submittingRef.current || !canConnect) return
    const attempt = tracker.begin()
    submittingRef.current = true
    setError(null)
    setBusy(true)
    try {
      await attempt.step(registry.add({ label, url, credential, wanted: attempt.live }))
      clear()
      onConnected()
    } catch (err) {
      if (!attempt.live()) return
      setError(err instanceof Error ? err.message : "Could not connect to the server.")
    } finally {
      if (attempt.live()) {
        submittingRef.current = false
        setBusy(false)
      }
    }
  }

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault()
    void submit()
  }

  return (
    <Dialog
      open={open}
      size="md"
      title="Connect a server"
      initialFocus={nameRef}
      onKeyDown={keepEscape}
      onOpenChange={(next) => {
        if (!next) close()
      }}
      className="settings-mcp-dialog"
      data-gateway-dialog=""
      footer={
        <>
          <Button type="button" variant="tinted" disabled={busy} onClick={close}>
            Cancel
          </Button>
          <Button
            type="submit"
            form={ids.form}
            disabled={!canConnect}
            data-gateway-submit=""
          >
            {busy ? "Connecting…" : "Connect"}
          </Button>
        </>
      }
    >
      <form
        id={ids.form}
        noValidate
        className="settings-form"
        onSubmit={handleSubmit}
        data-gateway-add=""
      >
        {error ? <DialogAlert>{error}</DialogAlert> : null}
        <div className="settings-form-section">
          <div className="settings-field">
            <label htmlFor={ids.name}>Name</label>
            <input
              ref={nameRef}
              id={ids.name}
              type="text"
              className="settings-input"
              placeholder="Work Devbox"
              value={label}
              onChange={(event) => setLabel(event.target.value)}
              disabled={busy}
            />
          </div>
          <div className="settings-field">
            <label htmlFor={ids.url}>Address</label>
            <input
              id={ids.url}
              type="url"
              className="settings-input settings-input-mono"
              placeholder="wss://box.example.com"
              value={url}
              onChange={(event) => setUrl(event.target.value)}
              disabled={busy}
            />
          </div>
          <div className="settings-field">
            <label htmlFor={ids.credential}>Credential</label>
            <input
              id={ids.credential}
              type="password"
              className="settings-input"
              placeholder="Device or owner token"
              value={credential}
              onChange={(event) => setCredential(event.target.value)}
              disabled={busy}
            />
          </div>
        </div>
      </form>
    </Dialog>
  )
}
