
@id("tool.owner")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"tool.call",
  resource is Nessa::Tool
);

@id("tool.helper")
permit (
  principal is Nessa::Helper,
  action == Nessa::Action::"tool.call",
  resource is Nessa::Tool
)
when {
  (resource.source == "claude" && ["Read", "Glob", "Grep", "LS", "ToolSearch"].contains(resource.name)) ||
  (resource.source == "codex" && resource.name == "read") ||
  (resource.source == "gateway" &&
    [
      "decision_screen",
      "helper_read_project_context",
      "helper_read_chat",
      "helper_list_project_artifacts",
      "helper_read_project_artifact",
      "helper_notes_edit",
      "helper_propose_rule",
      "read_turn",
      "read_changes",
      "project_rules"
    ].contains(resource.name))
};

@id("tool.reads")
permit (
  principal is Nessa::Grant,
  action == Nessa::Action::"tool.call",
  resource is Nessa::Tool
)
when {
  ["read_only_tools", "no_shell"].contains(principal.toolPreset) &&
  ((resource.source == "claude" && ["Read", "Glob", "Grep", "LS", "ToolSearch"].contains(resource.name)) ||
   (resource.source == "codex" && resource.name == "read"))
};

@id("tool.edits")
permit (
  principal is Nessa::Grant,
  action == Nessa::Action::"tool.call",
  resource is Nessa::Tool
)
when {
  principal.toolPreset == "no_shell" &&
  ((resource.source == "claude" &&
    ["Write", "Edit", "MultiEdit", "NotebookEdit", "TodoWrite", "WebFetch", "WebSearch"]
      .contains(resource.name)) ||
   (resource.source == "codex" &&
    ["edit", "delete", "move", "search", "fetch", "think"].contains(resource.name)) ||
   (resource.source == "gateway" &&
    ["artifacts_publish", "artifacts_fetch"].contains(resource.name)))
};

@id("tool.preset.ask_everything")
permit (
  principal is Nessa::Grant,
  action == Nessa::Action::"tool.call",
  resource is Nessa::Tool
)
when { principal.toolPreset == "ask_everything" };

@id("tool.preset.all")
permit (
  principal is Nessa::Grant,
  action == Nessa::Action::"tool.call",
  resource is Nessa::Tool
)
when { principal.toolPreset == "all" };
