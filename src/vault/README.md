# Local vault UI

`application/ports.ts` is the lifecycle seam; the only secret it answers is a new recovery code, once; `controller.ts` owns one
coalesced dialog request and fences asynchronous reads against a later submit or
mount. The controller retains no password. `adapters/native.ts` uses the native
app's retained pipe connection; `adapters/gateway.ts` uses the browser's existing
authenticated SDK connection. Native status reads share one
answer, because a mount replay and the window's focus can ask together. The app's pipe takes one
call at a time, so a read waits for the running command and a command for the running
read; two commands never queue, and none is sent twice.

`ui/provider.tsx` composes the dialog for onboarding and desktop protected-use
requests. `ui/dialog.tsx` owns transient password inputs, confirmation and optional
help. When the gateway says a password needs a recovery code first, the same dialog
shows the code step and holds the typed password until the code is confirmed or the
dialog closes. `model/recovery-code.ts` is that step, one for setup, a password
change and the Settings row; `ui/recovery-code.tsx` draws it. A protected-use hook retains its requester identity and the UI kit's nearest
portal container, so a Settings prompt renders above Settings. Leaving that
requesting surface cancels an unsubmitted dialog. Policy and cryptographic admission remain in the gateway. Canceling the UI
does not unlock data. How many characters to ask for
comes from the vault's status and the published contract, and the wait after wrong
passwords from the status too.

`VaultSource.biometrics` is Touch ID, offered only by the native adapter where the
host says it is available. The host keeps the passphrase (see the lifecycle page);
the window only asks it to unlock, and passes `remember` with a typed unlock.

`vault-preview.html` shows each dialog alone, for the `vault-*` coherence screens.

`testing/pretend-vault.ts` is a vault in memory that keeps the gateway's rules, for
the screen tests and the preview. Unit tests cover stale results, overlap and redacted refusals. The
`vault-*.ts` stories in `verification/eval/desktop/stories/` drive the dialog in
a browser, with a stand-in vault or a built gateway, and `github-live-events.ts` there checks the
window's GitHub side with scripted answers. `BUILTAPP-003` covers the native lease:
it sets up, unlocks and changes the gateway's own vault in the packaged Linux app.
See the [lifecycle](../../docs/state/services/gateway/local-vault.md).
