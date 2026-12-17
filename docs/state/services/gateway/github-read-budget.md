---
id: gateway-github-read-budget
title: Share one GitHub budget and answer cache per sign-in
kind: statechart
status: implemented
parent: gateway
summary: Every gateway read of GitHub with the person's sign-in goes through one
  budget and one answer cache per token. GitHub's rate-limit headers are the
  authority, nothing is sent while they hold reads back, a held answer is sent
  back as an ETag, and a 304 is served the body that ETag named.
sources:
  - docs/state/tla/services/gateway/GithubReadBudget.tla
  - crates/nessa-gateway/src/github/application/budget.rs
  - crates/nessa-gateway/src/github/application/connections.rs
  - crates/nessa-gateway/src/github/application/ports.rs
  - crates/nessa-gateway/src/github/infrastructure/api.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/GithubReadBudget.tla
  config: tla/services/gateway/GithubReadBudget.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T07:12:01.638Z
  config: tla/services/gateway/GithubReadBudget.cfg
  modelDigest: 32fff545d8ca17a2ad6c84899ef4939f9909cc149c7db897dfff00cffa487c00
  states: 565
  held:
    - NoSendWhilePaused
    - CacheIsTokens
    - PauseIsTokens
    - ServedIsCurrent
  broke: []
  unchecked: []
---
# Share one GitHub budget and answer cache per sign-in

Two things in the gateway read GitHub with the person's sign-in: an agent's
repository read ([GitHub reads](github-reads.md)) and an issue's linked
work ([Read an issue's linked GitHub work](issue-linked-work.md)). GitHub
counts both against one token's rate limit, so the gateway keeps one
budget and one answer cache for that token, in `GithubConnections`. Nothing
of it is written to disk. The issue sync runs in the built-in GitHub
provider, a process of its own with the same token
([Switch GitHub sources to the provider](provider-cutover.md)), and paces
its own reads.

## What each answer carries

`GithubApi::read_conditional` returns the answer with GitHub's headers:

- `Date`: GitHub's clock when it answered.
- `ETag`: the answer's version.
- `x-ratelimit-remaining`, `x-ratelimit-reset` and `Retry-After`: the budget.

## The budget

```mermaid
stateDiagram-v2
    [*] --> open
    open --> open: answer with requests left
    open --> paused: rate limited, or none left
    paused --> open: reset time or Retry-After passed
    paused --> open: the token changed
    open --> open: the token changed
```

- **GitHub is the authority.** The pause lasts until `Retry-After`, else
  until `x-ratelimit-reset` when no requests are left, else a minute.
  Every read made with the sign-in, the account's own installations
  included, hands the budget the headers GitHub answered with, even when
  the body that followed was too large or cut off. The port has one read
  contract, so every adapter and test double answers with those headers.
- **Nothing is sent while paused.** A read asked then is answered
  `RateLimited` at once, the same answer GitHub would have given.
- **A pause is the token's.** An answer read with a token the sign-in no
  longer holds changes nothing. A new token starts with no pause.

## The answer cache

- A read whose path has an answer held for this token sends its `ETag` as
  `If-None-Match`, and keeps the held body it sent it for.
- A `304` is served that kept body, so a newer or older answer landing in
  the cache meanwhile never changes what a `304` means. GitHub does not
  count a `304` against the rate limit.
- A `200` with an `ETag` is held for the token it was read with, only while
  that is still the sign-in's token. Any other answer drops the path's held
  answer. At most 256 answers and 8 MiB are held, the least recently used
  going first.
- When the token changes, everything held is dropped.

```mermaid
sequenceDiagram
    participant R as Reader
    participant C as GithubConnections
    participant H as GitHub
    R->>C: read(path)
    alt paused for this token
        C-->>R: RateLimited
    else
        C->>C: held answer for this token and path?
        C->>H: GET path, If-None-Match when held
        alt 304
            H-->>C: Not Modified, headers
            C-->>R: the body sent for, and GitHub's Date
        else 200
            H-->>C: body, ETag, headers
            C->>C: hold it if the token is unchanged
            C-->>R: body and GitHub's Date
        else rate limited
            H-->>C: 403 or 429, headers
            C->>C: pause the token until GitHub says
            C-->>R: RateLimited
        end
    end
```

## Model coverage

[GithubReadBudget.tla](../../tla/services/gateway/GithubReadBudget.tla)
models GitHub's resource moving, the token changing, reads sent with or
without an ETag, GitHub answering 200, 304 or its rate limit, and the
pause lifting. It checks:

| Rule | Meaning |
|---|---|
| NoSendWhilePaused | Nothing is sent while GitHub's rate limit holds reads back. |
| CacheIsTokens | What is held belongs to the sign-in's current token. |
| PauseIsTokens | A pause is the current token's. |
| ServedIsCurrent | Every answer served, a 304 included, is the version GitHub had when it answered. |

Negative controls are in `scripts/state-docs/probes/issues-github.mjs`.
