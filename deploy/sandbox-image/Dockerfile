# syntax=docker/dockerfile:1
# The org sandbox image (P2-6a). nessa-sandbox-runner runs under tini, which
# reaps orphans and passes its environment through unchanged. The runner's
# helpers go in /opt/nessa/bin, and the pinned ACP agents go at the paths
# AgentLaunchSpec names (tests/image.rs checks them). The runner creates its
# own directories at boot. Build from the repository root:
#
#   docker build -f deploy/sandbox-image/Dockerfile -t nessa-sandbox .
#
# The provider starts the image with NESSA_RUNNER_URL and NESSA_BOOTSTRAP_TOKEN,
# plus NESSA_RUNNER_EGRESS and NESSA_RESTORE_URL/SHA256, and with
# CAP_NET_ADMIN for nftables.
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p nessa-sandbox-runner --bins

FROM node:22-bookworm-slim AS agents
WORKDIR /opt/nessa/agents
COPY crates/nessa-sdk/harnesses/claude-acp/package.json crates/nessa-sdk/harnesses/claude-acp/package-lock.json claude/
COPY crates/nessa-sdk/harnesses/codex-acp/package.json crates/nessa-sdk/harnesses/codex-acp/package-lock.json codex/
RUN cd claude && npm ci --omit=dev && ln -s node_modules/.bin/claude-agent-acp claude-agent-acp \
    && cd ../codex && npm ci --omit=dev && ln -s node_modules/.bin/codex-acp codex-acp

FROM node:22-bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git nftables tini \
    && rm -rf /var/lib/apt/lists/*
COPY --from=agents /opt/nessa/agents /opt/nessa/agents
COPY --from=build /src/target/release/nessa-sandbox-runner /usr/local/bin/nessa-sandbox-runner
COPY --from=build /src/target/release/nessa-token-helper /src/target/release/nessa-git-credential /src/target/release/nessa-mcp-stand-in /opt/nessa/bin/
ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/nessa-sandbox-runner"]
CMD ["run"]
