# Local vault UI

`application/ports.ts` is the secret-free lifecycle seam; `controller.ts` owns one
coalesced dialog request and fences asynchronous reads against a later submit or
mount. The controller retains no passphrase. `adapters/native.ts` uses the native
app's retained pipe connection; `adapters/gateway.ts` uses the browser's existing
authenticated SDK connection. Only readonly native status reads coalesce.

`ui/provider.tsx` composes the dialog for onboarding and desktop protected-use
requests. `ui/dialog.tsx` owns transient password inputs, confirmation and optional
help. A protected-use hook retains its requester identity and the UI kit's nearest
portal container, so a Settings prompt renders above Settings. Leaving that
requesting surface cancels an unsubmitted dialog. Policy and cryptographic admission remain in the gateway. Canceling the UI
does not unlock data. Setup strength consumes the published vault contract.

`VaultSource.biometrics` is Touch ID, offered only by the native adapter where the
host says it is available. The host keeps the passphrase (see the lifecycle page);
the window only asks it to unlock, and passes `remember` with a typed unlock.

`vault-preview.html` shows each dialog alone, for the `vault-*` coherence screens.

Unit tests cover stale results, overlap and redacted refusals. The
`vault-*.ts` stories in `verification/eval/desktop/stories/` drive the dialog in
a browser with a stand-in vault, and `github-live-events.ts` there checks the
window's GitHub side with scripted answers. `BUILTAPP-003` covers the native lease:
it sets up, unlocks and changes the gateway's own vault in the packaged Linux app.
See the [lifecycle](../../docs/state/services/gateway/local-vault.md).
