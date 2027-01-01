# Notes on the packages and scripts

What the opening comments of these modules explained and no other page did. Each
section was moved here when the comments left the source (#1518); the code and its
tests are what holds.

## `packages/nessa-client/src/protocol/index.ts`

Protocol layer — typed wire frames aligned with `protocol/schemas/v1/`.

Decode incoming JSON once at the boundary; handlers work with typed frames,
not untyped `JSON.parse` results.

```
WebSocket text
     │
     ▼
parseWireMessage ──► Frame
     │
     ├── event  → application event bus
     └── res    → transport request registry
```

## `scripts/build-icon.mjs`

Composes the app icon as a single SVG: the gradient wash, the agent's
painting multiplied into it, and film grain over the whole frame.

This exists because the icon has to be built twice. On screen the wash is
`GradientSurface`, which paints CSS radial gradients; the shipped icon is
rasterised by resvg, which runs no CSS at all. So the same picture is
described here in SVG, from the same numbers — `AGENT_ICON_WASH` and the
component's own bloom stations — rather than eyeballed into agreement.

The painting itself cannot be written by hand: it is generated from a seeded
stream in the browser. It is lifted from /icon.html (the "as exported"
section) into `nessa-painting.svg` and embedded here verbatim.

  node scripts/build-icon.mjs > src-tauri/icons/nessa-icon.svg

## `scripts/desktop/apple-credentials.mjs`

Decides whether a build signs, notarizes, or does neither — and says so.

The decision has to happen before the tool runs, because the tool cannot be
told "not configured" through the variables it reads. `tauri build` looks for
`APPLE_CERTIFICATE` with `var_os`, which answers "is this variable set", not
"does it have anything in it". A workflow that maps a missing secret into
`env:` sets the variable to the empty string, so the tool takes the import
branch, base64-decodes nothing, and runs `security import` on an empty file.
The build then fails, in a step whose whole point was to be dormant until the
secrets exist. There is no way to write an unset variable in a job's `env:`,
so the names the tool reads are never written there: they are promoted into
the environment here, only once there is something to put in them.

It is also where a half-configured repository is caught. A certificate with
no password, or two of the three App Store Connect values, is somebody in the
middle of setting this up — and the failure it would otherwise cause arrives
late, inside the bundler, saying something about a keychain. Said here it
names the secret that is missing.

## `scripts/desktop/development-identity.mjs`

Gives a build made on somebody's own Mac a signature that stays the same.

macOS remembers a permission, such as a keychain item or Screen Recording, for
the signature that asked. An ad-hoc signature is a new one for every build, so
every install asked for everything again. An Apple Development certificate is
free with Xcode and doesn't change between builds.

  release credentials, an identity somebody named, or CI ─▶ not looked at
  a certificate that signs a trial file ──────────────────▶ every part uses it
  none, or it can't be used within two minutes ───────────▶ ad-hoc, and it says so

It travels as `NESSA_DEVELOPMENT_SIGNING_IDENTITY`, not as
`APPLE_SIGNING_IDENTITY`: the latter claims a release, which is then checked for
Developer ID, a timestamp and notarization. The first use can bring up a macOS
question about the certificate's key; "Always Allow" ends it.
`APPLE_SIGNING_IDENTITY=-` still asks for an ad-hoc build.

## `scripts/desktop/import-certificate.mjs`

Puts the Developer ID certificate where `codesign` can find it, early.

The bundler imports the certificate itself, into a temporary keychain it
makes and throws away — but it does that when it signs the app, which is
after `beforeBuildCommand` has already assembled and signed the runtime tree.
So at the moment `prepare-macos.mjs` needs an identity there is no keychain
holding one, and the nested executables would go on being signed ad-hoc no
matter how well the release is configured.

  import-certificate ─▶ prepare-macos signs the runtime ─▶ tauri signs the app
       (this file)          (needs an identity here)         (imports its own)

Both imports are deliberate. This one is ours and is deleted by the workflow
step that always runs; the bundler's is its business and it cleans up after
itself. Neither touches a login keychain, so nothing here outlives the job.

Dormant without credentials: a developer's build, and a repository that has
not been given secrets yet, both exit having done nothing and say so. The
runtime is then signed ad-hoc, exactly as it was before any of this existed.

## `scripts/desktop/notarize-disk-image.mjs`

Notarizes and staples the disk image, which nothing else does.

The bundler notarizes the `.app`, staples its ticket, and then builds the
`.dmg` around it and stops. That leaves the app fine and the disk image
without a ticket of its own — and the disk image is the artifact a person
downloads, so it is the one Gatekeeper inspects first, before anything has
been copied out of it. Without a stapled ticket that check is an online
lookup, and the machine that cannot reach Apple on first launch is exactly
the case stapling exists for.

  tauri build ─▶ .app notarized + stapled ─▶ .dmg built ─┐
                                                         │
  this file ────────────────────────────────────────────▶├─▶ .dmg notarized
                                                         │   + stapled
  verify-macos-bundle.mjs ───────────────────────────────┴─▶ both validated

Submitting a second time is not a waste: a ticket is issued for the artifact
submitted, and the disk image is a different artifact from the app inside it.
The submission is quick — Apple has already seen and accepted the contents.

Dormant unless the build notarized: no App Store Connect key means the app
has no ticket either, and there is nothing here to be done about that.

## `scripts/desktop/platform-gates.mjs`

Finds code the desktop host compiles on every platform but only macOS can
reach.

`-D warnings` makes dead code an error, and the host is full of macOS-only
adapters. A helper written beside one of them, without the gate the adapter
itself carries, compiles fine here and fails the Windows and Linux jobs —
twice on one branch so far, `KEYCHAIN_SERVICE` and then `stage_port`. The
compiler is the authority on this and cannot be consulted: checking another
target needs a cross-toolchain, because the updater's dependencies build C.

So this reads the source instead, and is honest about being a heuristic. It
answers one question — is every reference to this thing inside code only
macOS builds — and reports what it finds rather than proving anything. It
looks at whole modules and at items declared at the top level of a file; it
does not look inside `impl` blocks, and it cannot see a name reached through
a macro or a trait object. A finding is a thing to go and read.

References from `#[cfg(test)]` scopes do not count as reaching an item,
which is what the compiler does: `cargo clippy --all-targets` still computes
dead code for the build without tests, and that is the build that ships.

## `scripts/desktop/release-version.mjs`

Whether the version a release tag claims is the version the build will carry.

Three files name the version independently — `package.json`,
`src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` — and only the last of
them reaches the updater. A tag that disagrees with `tauri.conf.json`
publishes `latest.json` under one version describing a bundle that reports
another, so every installed app either sees an update it already has or never
sees one at all. Nothing later in the release fails; it just quietly does not
work. So this runs first, before a runner is paid for, and stops the release.

  tag v0.1.0 ─┐
              ├─▶ agreement ─▶ Agreed(version) ─▶ everything downstream
  package.json│                     │
  Cargo.toml  │                     └─▶ Disagreed(sources) ─▶ release stops
  tauri.conf.json

The parsing and the rule are pure and tested; the CLI at the bottom is the
only part that reads files. On success it prints the agreed version, and
nothing else, to stdout — the workflow captures that as the version every
later job names artifacts with, so no job re-derives it.

  node scripts/desktop/release-version.mjs --tag v0.1.0

## `scripts/desktop/runtime-signing.mjs`

How the bundled runtime's own executables get signed.

`Contents/Resources/runtime` holds the Mach-O files Tauri never touches:
`nessa`, `nessa-mcp`, the Node binary the agent harness runs on, and, when
the runtime was built with terminals, `nessa-terminal-helper`.
The bundler signs the app and what is inside `Contents/MacOS`; a resource is
a file to it, so whatever signature these arrive with is the one that ships.
They arrived ad-hoc, and Apple's notary service rejected v0.1.0 for it three
times over per binary — not a Developer ID signature, no secure timestamp,
no hardened runtime.

  APPLE_SIGNING_IDENTITY set ──▶ Developer ID, --timestamp, --options runtime
  unset (a developer's build) ─▶ the Mac's Apple Development certificate, else ad-hoc

The identity is not looked up here. `apple-credentials.mjs` decides what a
build signs with and `import-certificate.mjs` puts the certificate somewhere
`codesign` can find it; this only turns that decision into arguments, which
is why it is a pure function with tests rather than a call to `security`.

The bundled `claude` binary under `claude-acp/node_modules` is deliberately
outside the executable layout. It arrives from npm already signed by
Anthropic with a hardened runtime, the notary log confirms it passes, and
re-signing somebody else's binary with our identity would replace a signature
we can vouch for with one we cannot.

## `scripts/eslint/inherited-lookups.mjs`

`in` is not an existence check.

`key in table` walks the prototype chain, so it is true for every name
`Object.prototype` carries — `constructor`, `toString`, `valueOf`,
`__proto__` — none of which any table put there. That is how
`NESSA_STAGE=toString` passed the guard in `src/env/gateway-ports.ts` and
came back out as `http://127.0.0.1:function toString() { [native code] }`.
`Object.hasOwn` asks the question the guard meant to ask.

The rule is deliberately narrower than the one #110 wished for. "No computed
member access with a key typed `string`" needs type information, and with it
the rule is still wrong in both directions here: it misses `gateway-ports.ts`
entirely, because a cast had already laundered that key into the `Stage`
union, and it fires on nine correct lines that walk a parsed-JSON bag with
their own literal keys. This shape needs no types, has no exceptions in this
repository, and is the one the flagship bug was made of.

A literal on the left is the safe direction and is allowed: there the object
is the untrusted thing and the key is ours, which is how every `in` in
`packages/nessa-client/src/protocol/validate.ts` reads. `#brand in object` is
a private-field check and cannot reach a prototype member at all.

Scope is `src`, `packages`, and `verification` in `eslint.config.js`, and
`scripts` through `scripts/eslint/inherited-lookups.config.mjs`. The app
config ignores `scripts` globally, so that file is how `pnpm lint` reaches
them. `scripts/gateway-port.mjs` reads the same variable against the same
table as the flagship case; the rule covers it, and
`scripts/gateway-port.test.mjs` still checks the behavior.

## `scripts/eslint/one-clock.mjs`

Time is read through the clock, never straight off the platform.

`Date.now()`, `new Date()` with no argument, `Date()` and `performance.now()`
read the machine's clock where they stand, and `Date.now` handed on uncalled
gives the real clock to whatever takes it. A deadline measured that way can only be
tested by waiting for it on the wall, and a seeded or paused page cannot
freeze it. CODING_STANDARDS.md gate 9 puts the clock behind a seam like any
other outside read: composition reads it and hands a `() => number` down
(`ClockProvider`, `monotonicWallClock`), and the code below takes that.

`eslint.config.js` turns this on for `src` and `packages` and off for the
clock adapters, composition and tests, which are where the platform's clock
is allowed. Timers (`setTimeout`, `requestAnimationFrame`) are not reads and
are not covered here.

## `scripts/eslint/one-surface.mjs`

Surfaces drawn over or in place of one another go through one place each.

What a cover hides is hidden in one place.

A cover (Settings, the Agents overview, the New channel flow) stands over a
region that stays mounted and painted under it. `coverRegion` in
`src/desktop/ui/cover.ts` makes that region inert and marks it
`data-under-cover`, which has a FLIP slide it with its cover, so the cover's
own motion never shows it. A region made inert by hand is read as a column
that folded away: it is left where it lands and shows beside the sliding
cover (CODING_STANDARDS.md, "Covers").

And a switch from one live view to another animates in one place:
`switchSurface` (`src/desktop/ui/surface-switch.ts`), one view transition
of two pictures. A `startViewTransition` of its own skips reduced motion
and the webview's fallback.

`eslint.config.js` turns this on for `src/desktop` and off for those two
files and tests. An `inert` prop in JSX — a folded column, a closed card —
is not covered here.
