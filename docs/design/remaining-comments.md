# Which comments stay in the source

[Source comments](../../CODING_STANDARDS.md#source-comments) says source carries no
prose comments. The whole repository was swept once under #1518. This page lists what
the sweep left and why. `node scripts/source-comments.mjs check` holds the rest.

## Comments that something reads

| What stays | Why |
| --- | --- |
| `SAFETY:` notes beside `unsafe` | They say why the code is safe, and #1518 keeps required safety explanations. |
| `///` and `//!` in the SDK crates | They are the published documentation of the SDK. |
| `///` and `//!` where a module denies `missing_docs` | The compiler asks for them. |
| `/** */` in the client files listed in `publishedClientFiles` | They are the published documentation of the client, and `pnpm client:docs:check` asks for part of them. |
| Directives, such as `@ts-expect-error`, `prettier-ignore`, `@vite-ignore`, `shellcheck` | A tool acts on them. Only the files named in `eslint.config.js` may switch an ESLint rule off for one line. |
| Licence lines and "do not edit" lines | The licence, or the generator, puts them there. |

## Files left as they were written

| Files | Why |
| --- | --- |
| Generated files, and the two `helper.mjs` bundles | Their generator owns them. |
| Five scripts in `scripts/subagent-contracts/` (`acp-session`, `capture`, `evidence`, `metadata`, `processes`) | The recorded evidence names their hashes. Changing one means recording it again. |
| `scripts/cloud/startup.test.mjs` | It has six comments. Its tests could not run on the machine that did the sweep, so it was left for someone who can run them. |
| Fixtures, golden files and stored evidence | They are kept as they were recorded. |
| SQL files | SQLite keeps the text of a `CREATE` statement, comments included, and some stores compare that text when they open a database. Removing a comment could make a new version refuse an old database. |
| Configuration: YAML, TOML, Dockerfiles, the `justfile` | It is not source. The check does not read it. |

## How the sweep was checked

Each changed file was compared before and after without its comments: Rust token by
token, TypeScript and JavaScript by syntax tree, CSS as text, shell as the function
Bash reads. The pull requests of #1518 name the few files where code changed too.

Long explanations that no other page had are in the [module notes](module-notes/).
