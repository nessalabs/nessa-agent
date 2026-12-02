# Dictate Close document-binding probe

This is a disposable standalone Cocoa/WKWebView test, not a Tauri/Wry host
or a product Close implementation. It initializes AppKit on the process main
thread and drives a single offscreen WebView with a nonpersistent website data
store. A loopback server delivers one embedded synthetic page on an ephemeral
port. The fixture does not load the Nessa profile, connect to the gateway,
access credentials, request permissions, use the microphone, or need
Accessibility automation.

On an authorized hosted Mac:

```sh
sw_vers
uname -m
git rev-parse HEAD
cargo clippy --locked -p nessa-app --no-default-features --test dictation_close_acceptance -- -D warnings
cargo test --locked -p nessa-app --no-default-features --test dictation_close_acceptance
```

Record the exact source and runner/OS with stdout, stderr, and exit status.
Place a job timeout around the process as a backstop to the fixture's shared
12-second callback deadline. A successful run must exit zero and publish the
terminal `PASS` receipt. An earlier per-epoch receipt does not make a failed or
timed-out run a pass. Non-macOS runs emit `NOT RUN` without claiming native
evidence.

Before granting either epoch, the probe checks the native provisional/commit
pair against the navigation object returned by first load or reload. Both
documents and both child frames use the identical URL on the identical WebView.
The receiver checks the two
native WebView references, frame request URL, security origin and main-frame bit
before processing a message. The same-URL child must both be refused natively
and report that its JavaScript Promise rejected. For each main document the
host holds the Ready reply, matches the document's closure-local marker against
an independent native main-frame evaluation after commit, and grants the host's
epoch through the originating WebKit Promise. A real native message from that
document must acknowledge its exact marker and epoch.
Before the replacement acknowledges, its page submits a premature Park
receipt with its correct marker and epoch. The host must refuse it before
accepting the replacement's normal Ack and subsequent Park.

Before reload the host clears authority for epoch 1, but keeps a test-only
copy of a second outstanding reply block from that document. After epoch 2
binds and acknowledges, the fixture settles the old reply and independently
checks that the replacement's parked Promise is still pending. It then settles
the replacement's own reply, which must deliver the replacement epoch and
leave its marker unchanged. If WebKit runs the original document's continuation,
the host refuses its exact retired receipt without granting it authority.
The stale Ack payload comes from the replacement's current sender with epoch 1;
the probe must refuse it. This is not a delayed Ack from the old document and
does not qualify old-sender Ack rejection. The fixture fails if an unexpected
delivery is observed before that completion barrier. This demonstrates the
observed schedule, not a guarantee about all WebKit callbacks.
The current-document evaluation is a registration check and test driver only;
it does not dispatch Prepare or transport an Ack.

The fixture does not test Wry delegate forwarding, packaged custom
protocol origins, document-start injection, destruction, Dock/tray policy,
native hide ordering, the product capture adapter, or macOS 13.5 support.
Those remain separate from this transport probe.
