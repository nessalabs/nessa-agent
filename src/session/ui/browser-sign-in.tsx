import type { FormEvent } from "react"
import "./browser-sign-in.css"

export function BrowserSignIn({
  busy = false,
  error,
  onConnect,
  onRetry,
}: {
  busy?: boolean
  error?: string
  onConnect: (token: string) => void
  onRetry?: () => void
}) {
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = event.currentTarget
    const data = new FormData(form)
    onConnect(String(data.get("token") ?? ""))
    form.reset()
  }
  return (
    <main className="nessa-browser-login">
      <form onSubmit={submit} className="nessa-browser-card">
        <h1>Connect to Nessa</h1>
        <p>Use an access token from your local Nessa server.</p>
        <input
          name="token"
          type="password"
          aria-label="Access token"
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? "browser-token-error" : undefined}
          placeholder="Access token"
          autoComplete="off"
          required
          maxLength={16384}
          disabled={busy}
          spellCheck={false}
        />
        {error && (
          <p id="browser-token-error" role="alert">
            {error}
          </p>
        )}
        <button type="submit" disabled={busy}>
          {busy ? "Connecting…" : "Connect"}
        </button>
        {onRetry && (
          <button type="button" onClick={onRetry} disabled={busy}>
            Retry connection
          </button>
        )}
        <small>Lasts 30 idle days, or until the token expires.</small>
      </form>
    </main>
  )
}
