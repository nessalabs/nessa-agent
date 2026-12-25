# Browser enterprise auth

## User intent

A person using the in-app browser at a company can reach a site that asks
for a client certificate, a private certificate authority, Kerberos, or a
passkey. The certificate and the authority come from the browser policy and
an enterprise auth file. They apply only to the host that asked. A build
that does not hold Apple's passkey entitlement tells the person, in the
browser toolbar, "Passkeys aren't available in this build. Open in your
browser" and that action opens the current page in the system browser.

This slice is the decision and the host wiring. It does not draw Settings
rows for the managed policy, and it does not turn on the Apple entitlement
in local or fork builds. Live activation of that entitlement waits until
the app is submitted to Apple.

Parent rules: BROWSER-013, BROWSER-014, and BROWSER-027 in
[In-app browser](browser.md). The allowlist, the proxy, and the extra CA
bundle stay in [Browser host patterns and policy](browser-policy.md). The
hook vocabulary stays in [Browser phase contracts](browser-contracts.md).

## Invariants

- An extra CA is offered only for a server-trust challenge whose host and
  port the policy allowlist matches. A proxy challenge, a missing or
  unparseable host, port 0, an empty bundle, and a host outside the
  allowlist keep the system roots. The trust answer is
  `TrustWithExtraAnchors`, which still checks the certificate name. This
  slice has no answer that skips hostname checks.
- A client certificate is presented only when one configured offer matches
  that host and port, the server's issuer list allows it when the server
  sent one, and the offer has material or the platform already listed that
  certificate. Two matches cancel. A proxy challenge cancels. A host the
  allowlist denies cancels, so the operating-system picker does not open
  for it. No policy means the operating-system picker may open, and no
  configured key is attached. After this process has handed a PKCS#12
  identity to the platform, a later client-certificate challenge that
  would have opened that picker is cancelled instead. The pinned wry
  revision imports that PKCS#12 into the Windows user certificate store
  and removes it when the webview is dropped. Cancelling the picker stops
  the in-app browser from offering that identity to a host the offer does
  not name. Another process running as the same user can still use a key
  that remains in the store, and a crash skips the drop.
- The enterprise file holds host patterns, a subject, an optional issuer,
  and a certificate fingerprint. Private keys, PKCS#12 blobs, and
  passphrases are files beside it, read into memory that redacts its debug
  text. A PKCS#12 file is accepted only as a DER sequence inside the size
  cap and is refused when it contains PEM armor. It is not parsed to prove
  it holds the named certificate. It is still presented only for a host the
  offer names. A password, a private key, or any other unknown field refuses that
  entry or, at the top of the file, the whole file. The refusal records a
  fault code. It does not record the text.
- An unreadable file, a file that is not JSON, a repeated key, and a list
  over its cap produce an empty configuration for the part that failed.
  The host keeps running.
- Kerberos hosts are the configured hosts the allowlist covers. Windows
  receives them as one `--auth-server-allowlist=` argument. The argument
  never contains a bare `*`, a space, or a flag that disables WebAuthn.
  No allowlist means no argument, so the browser's own negotiate default
  is left alone. macOS has no WebView2 allowlist. The same covered hosts
  are the checked list. WebKit still answers Negotiate from the login
  ticket cache, because this wry build does not expose an HTTP negotiate
  challenge.
- Windows Hello stays the WebView2 platform authenticator. The browser
  arguments this slice adds do not disable it. On macOS the process is
  asked whether it holds
  `com.apple.developer.web-browser.public-key-credential`. Held: the
  platform receives the WebAuthn request. Not held, or any read error:
  the page's credential request is refused and the toolbar shows the
  fallback sentence. The entitlement is only in
  `src-tauri/Entitlements.official.plist`. `tauri.conf.json` keeps
  `Entitlements.plist`, which does not contain that key, so a local or
  fork signature can still launch.
- A client-certificate presentation and an extra-CA trust are written to
  the audit line before they are applied. If the line cannot be written,
  the certificate is not presented and the extra CA is not added. Cancel
  and the system default still proceed. The line names the host only when
  it parses as a host. It names the action, the cause, and the webview as
  the initiator. It does not name a key, a passphrase, or a PEM block.
- The profile chart does not change. This handler does not open, close, or
  retarget a view. The CA bundle remains an input that chart already
  treats as network configuration. No state page moves.

## Requirements

- **BRENT-001** [property]: For every host, port, proxy bit, and bundle in the finite set, extra-CA trust is offered exactly when the challenge is not a proxy, the port is not 0, the host parses, the bundle is non-empty, and the allowlist matches. Every other combination keeps the system default.
  Required scenarios: unrelated-host
- **BRENT-002**: A client certificate is presented for the host it names and not for another host, a proxy, an issuer the server did not list, or a second matching offer. The operating-system certificate is selected by index only when that platform list contains the offer. A missing key cancels.
  Required scenarios: mtls-custom-ca
- **BRENT-003**: A document that is not JSON, repeats a key, names an unknown field, or carries a private key or passphrase does not yield a usable offer, and the fault text does not contain that secret. A list over its cap is dropped whole.
  Required scenarios: unreadable-config
- **BRENT-004**: The Windows negotiate argument is the Kerberos hosts the allowlist covers, and nothing else. A host outside the allowlist is absent. No allowlist produces no argument. The argument does not disable platform passkeys. The macOS checked list is that same host list.
  Required scenarios: kerberos-from-policy
- **BRENT-005**: macOS without the WebAuthn entitlement, Linux, and any other system use the fallback sentence "Passkeys aren't available in this build. Open in your browser". macOS with the entitlement, and Windows, use the platform authenticator. The default entitlements file does not contain the WebAuthn key. The official file does, and it keeps the default keys. A page that only offers passkeys while a name is typed (`mediation: "conditional"`) is refused without the sentence, and a build without the authenticator answers no when a page asks whether it has one, so the page offers another way in.
  Required scenarios: passkey-unavailable-fallback
- **BRENT-006**: When the audit line is not written, a presentation becomes a cancel and an extra-CA trust becomes the system default. A host that does not parse is recorded as `unscoped`. The audit JSON has no passphrase, private key, or PEM armor.
  Required scenarios: audit-downgrade

## Alternatives

- Trusting the extra CA for every host when the bundle is installed on the
  webview. wry's server-trust answer is per challenge, and a global install
  would change TLS for hosts the allowlist does not name.
- Putting the PKCS#12 blob or its passphrase in the JSON document. The
  policy decoder's errors are fault codes, and a document that is copied
  into a log would then contain the key. The files sit beside the document
  and their debug text is redacted.
- Selecting the first of several matching certificates. The wrong key
  would be offered to the server. The challenge is cancelled instead.
- Adding the WebAuthn entitlement to `Entitlements.plist`. A local
  signature that claims an entitlement Apple has not granted can fail at
  launch. The key lives in the official file, and `tauri.conf.json` does
  not point at it. `appEntitlements({ official: true })` is what a later
  signing job passes after Apple grants the entitlement.
- Cancelling HTTP negotiate inside the TLS challenge handler. This wry
  build does not deliver basic, digest, NTLM, or negotiate on that
  handler. Windows uses `AuthServerAllowlist`. macOS is checked, not
  intercepted.

## Plan

- [x] `decision` `decide_tls`, `kerberos_plan`, `passkey_support`, `commit_tls`, and the enterprise document decoder in `nessa-browser-policy`.
- [x] `host` The browser webview installs `with_authentication_challenge_handler`, the Windows negotiate argument, the passkey fallback script, and the audit line.
- [x] `entitlements` `Entitlements.official.plist` holds the WebAuthn key. The default file and `tauri.conf.json` do not.
- [ ] `eval` The P2 stories in [In-app browser](browser.md) still belong to the evaluation track. This slice proves the decision and the toolbar sentence.

## Verification

- `prop_brent_001_trust_is_allowlist` and `spec_brent_001_unrelated_host` in `crates/nessa-browser-policy/tests/enterprise.rs`.
- `spec_brent_002_mtls_custom_ca`, `spec_brent_003_unreadable_config`, `spec_brent_004_kerberos_from_policy`, `spec_brent_005_passkey_fallback`, and `spec_brent_006_audit_downgrade` in the same file.
- `browser-one-notice-in-page-color-chromium` in `verification/eval/desktop/stories/browser-one-notice-chromium.ts`, where the notice's button asks the host for the system browser.
- `spec_brent_002_host_material`, `spec_brent_002_passphrase_symlink_is_not_loaded`, and `spec_brent_002_pkcs12_closes_other_hosts` in `src-tauri/src/preview_pane/enterprise.rs`.
- `spec_brent_003_unreadable_config_does_not_panic` and `spec_brent_005_passkey_script` in the same file, and what the passkey script does in `src/desktop/browser/browser-passkey-script.test.ts`.
- `scripts/desktop/bundle-entitlements.test.mjs` checks the two plist files and that `tauri.conf.json` names the default file.
