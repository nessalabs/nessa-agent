# Packages Nessa ships from other repositories

Each folder is one built app package, compiled into Nessa by
`src/infrastructure/shipped.rs` and offered under Made by Nessa
(PLUGIN-018). Its digest is listed in `crates/nessa-apps-core/src/shipped.rs`.
Nothing here is edited by hand.

| Folder | Built from |
| --- | --- |
| `experiments` | `extensions/experiments/plugin` in [nessa-extensions](https://github.com/nessalabs/nessa-extensions), `pnpm build`, `dist/plugin` |

To ship a new version, raise `packageVersion` there, build, copy the folder, and
replace the digest with `sha256sum` of its `manifest.json`.
