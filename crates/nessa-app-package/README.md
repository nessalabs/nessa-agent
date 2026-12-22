# Static app packages

The headless verifier accepts a JSON manifest and a map of held asset bytes.
It checks that the manifest describes exactly those bytes and returns one
owned record. Callers can read the HTML entrypoint and the other assets
directly from that record.

The provisional version 1 manifest uses `schemaVersion` (1), `appId`,
`packageVersion`, `entrypoint`, optional `icon`, `assets`, and
`requestedCapabilities`. Each asset declares `path`, `sizeBytes`, and a
lowercase hexadecimal `sha256`. The entrypoint names a declared `.html` asset
and the icon, when present, names a declared asset. An optional `source` names
the domain the package comes from: two or more lowercase labels of letters,
digits and inner hyphens joined by dots (`AppSource` in `nessa-apps-core`); a
package without one is a local app. Paths use forward slashes
and have up to 240 bytes, eight components, and 64 bytes per component.
Components start with a lowercase ASCII letter or digit and use lowercase
letters, digits, dots, underscores and hyphens. Components cannot end in a dot
or use a Windows device name.

The parser rejects unknown fields and bounds the manifest JSON to 64 KiB and
128 asset declarations. The portable verifier accepts bytes that the caller
already holds. A separate Product transport would bound these bytes before
delivery. The five possible capability declarations are `list`, `read`,
`create`, `subscribe`, and `stop`, each at most once. Declarations confer no
authority. Integrity checks confirm correspondence with the manifest.

The optional `disposable-store` feature adds a private SQLite adapter for
local fixtures. An install writes the manifest and assets in one transaction.
Installing an existing app identity returns `AlreadyInstalled`. A load
reads a single database snapshot. It checks the stored identity, manifest,
asset paths, count, and lengths before selecting asset bytes, then verifies
those bytes before returning an owned record. The adapter has no mounted
Product route or authorization.

Inventory reads app IDs, versions, digests and sources from one snapshot.
The store also keeps the team's approved versions (app ID and digest) and
blocked source domains, at most 256 of each; `CedarAppVersionPolicy` decides
from them whether a version installs and whether the team vouches for it. An empty list means
the store has no installed records. Unreadable or invalid records return an
error. Asset integrity is still checked on load. Removal matches the exact
canonical ID and deletes its manifest and assets in one transaction.

Each installed app also has a shelf of records: JSON values under keys, each
with a revision and its writer (`write_record`, `delete_record`, `record`,
`records`). `nessa_apps_core::record` decides revisions, limits and cursors.
Records stay through an update and go with the app.

| Operation | Stored outcome |
| --- | --- |
| Remove an installed ID | That app and its assets are gone. Other apps keep their original records. |
| Remove an absent ID | Returns `NotInstalled`. |
| Removing the manifest fails after deleting its assets | The transaction rolls back the asset deletion. |
