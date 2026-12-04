# Packaged Close transport fixture

This test launches a disposable Tauri/Wry host on macOS with embedded fixture
assets at `tauri://localhost/desktop.html`. It doesn't launch the installed
Nessa app or load its profile, capabilities, provider, or capture device.
Non-macOS prints `NOT RUN`. The existing desktop package check runs this target
without a separate workflow.

After an inert same-origin bootstrap, the test installs a scoped observer
through Tauri's public WKWebView hook, retaining and forwarding the original
Wry navigation delegate. After each exact commit the host attaches a separate
native handler and evaluates the bridge only in that document's named content
world. The page's ordinary world must not see the marker or reply handler. It
verifies existing Started and Finished callbacks
and a real Wry navigation-policy denial. It binds both native top-level
navigation objects to independently evaluated document markers in the same
view at the same URL; their same-URL frames must be refused.

The test invokes AppKit Close and prevents default close on the Tauri event.
The original document receives its exact Prepare and parks before sending the
Ack. The fixture holds that reply until the replacement commits.
The retired JavaScript continuation must reach the native receiver with
actual old-sender ACKs for its original flight and for a current-flight
payload using the current document's marker, and both must be refused.
Native channel identity is independent of those payload bytes.
No old delivery is a failed test, not
evidence of refusal. The new listener must still be parked.

A synthetic capture ledger supplies terminal no-grant or the exact stopped
handle. Missing proof, a wrong handle, a timeout and a late ACK after expiry
leave the desktop visible. The driver observes expiry before
dispatching the late ACK. For an accepted current ACK, AppKit's
visibility is checked immediately in the same callback that consumes the
flight. The fixture observes both Dock-retained hide and tray-style dismissal,
plus the shared show effect and an independent synthetic Talk pill
window. It does not trigger Finder, tray or Talk clicks in the installed
product, prove physical capture or permission cleanup, qualify macOS 13.5,
or establish the observer is attached before Nessa's configured first load.

The same test target runs two fault cases in separate fixture processes before
the ordinary path. `late-dispatch` holds the actual bind callback until the
worker times out, then checks main-thread refusal and still-parked Ready.
`main-unwind` injects a Rust panic inside that bind before Ready extraction.
Both cases require the exact Ready rejection, absence of the WebKit message
handlers, and the restored Wry delegate while the view is still live, before
the sentinel Exit request. The parent requires the case-specific nonzero
status and ordered receipts, not a crash or ordinary `PASS`. The fixture does
not claim rollback of a started action or cleanup after native abort.

    cargo clippy --locked -p nessa-app --no-default-features --test packaged_dictation_close -- -D warnings
    cargo test --locked -p nessa-app --no-default-features --test packaged_dictation_close --test packaged_dictation_close_gate

Count native acceptance only when the exact hosted source emits both fault
receipts with live cleanup, then the normal old-sender, exact-stop, policy,
timeout and final `PASS` receipts and exits successfully. Cross-target lint
or a Linux skip is not a native pass.
