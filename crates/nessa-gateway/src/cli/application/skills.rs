//! Curated SEP-2640 Agent Skills shipped by `nessa mcp` so external agents
//! connecting to the gateway surface catalog know how to drive Nessa.
use nessa_agent_domain::mcp_skills::{SkillCatalog, SkillDefinition, SkillFile};
use std::sync::OnceLock;

/// The static SEP-2640 skill catalog served by `nessa mcp`.
pub fn skills() -> &'static SkillCatalog {
    static CATALOG: OnceLock<SkillCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        SkillCatalog::new(vec![SkillDefinition {
            skill_path: "drive-nessa".to_owned(),
            files: vec![
                SkillFile::markdown(
                    "SKILL.md",
                    "---\n\
name: drive-nessa\n\
description: Drive Nessa conversations, agent turns, workspace layouts, and gateway configuration over the nessa mcp surface catalog.\n\
---\n\n\
# Driving Nessa over MCP\n\n\
Each tool exposed by `nessa mcp` maps one-to-one to a Nessa gateway product method. Every call authenticates with this process's `nessa-mcp` credential and is authorized by Cedar on the gateway.\n\n\
## Quick start\n\n\
1. Discover existing threads with `sessions.list` or create a new one with `sessions.create`.\n\
2. Send a prompt with `sessions.send` (or guide an active turn with `sessions.steer`), inspect progress with `sessions.get` or `sessions.getActiveTurn`, and halt runaway execution with `turns.stop` or `reviews.cancel`.\n\
3. Handle pending approvals and questions via `reviews.read`, `questions.read`, and `questions.answer`.\n\
4. Read `references/conversations.md` for turn lifecycle and review patterns, and `references/workspace-and-tools.md` for workspace layouts and MCP management.\n",
                ),
                SkillFile::markdown(
                    "references/conversations.md",
                    "# Conversation lifecycle on nessa mcp\n\n\
## Creating and running turns\n\
- `sessions.create` opens a conversation and returns its identifier.\n\
- `sessions.send` submits a user message; `sessions.getReceipt` and `sessions.getNote` report delivery state.\n\
- Call `sessions.getIdentity` with sessionId for the selected model, title, ancestry and child threads. Call `sessions.getTranscript` with sessionId and optional includeTools, or `sessions.searchTranscript` with sessionId and query. Pass next as before until absent. Read an upload with `attachments.read` using its sessionId and attachmentId, following nextOffset as offset for base64 ranges.\n\
- `sessions.get` and `sessions.getEarlier` paginate transcript history; `sessions.getRecordsHead` / `sessions.listRecords` inspect the underlying record stream.\n\n\
## Reviews, approvals, and lifecycle\n\
- Use `sessions.setApprovalMode` or `sessions.setModel` to adjust execution settings.\n\
- Resolve pending reviews with `reviews.read` or `questions.answer`.\n\
- Clean up finished conversations with `sessions.close`, `sessions.archive`, or `sessions.delete`.\n",
                ),
                SkillFile::markdown(
                    "references/workspace-and-tools.md",
                    "# Workspaces and MCP controls on nessa mcp\n\n\
## Desktop workspace layout\n\
- Use `window.publish`, `window.arrange`, and `window.closePane` to organize open conversation panes.\n\n\
## Authorization and safety\n\
- Cedar on the gateway decides every call; a `not_allowed` refusal means the current `nessa-mcp` token lacks the grant named in the tool description.\n\
- Prefer read-only methods (`readOnlyHint: true`) to inspect state before calling destructive methods (`destructiveHint: true`).\n",
                ),
            ],
        }])
        .expect("nessa mcp skill catalog is valid")
    })
}
