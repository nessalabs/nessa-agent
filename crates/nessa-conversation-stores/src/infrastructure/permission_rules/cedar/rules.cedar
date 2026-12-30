
@id("rule.grant")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
);

@id("rule.grant.browser_needs_site")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  ["browser_read", "browser_navigate", "browser_act"].contains(resource.name) &&
  !(resource has site)
};

@id("rule.grant.reads_are_one_rule")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  ["browser_tabs", "browser_screenshot"].contains(resource.name)
};

@id("rule.grant.site_only_on_browser_rules")
forbid (
  principal,
  action == Nessa::Action::"rule.grant",
  resource is Nessa::Tool
)
when {
  resource has site &&
  !(["browser_read", "browser_navigate", "browser_act"].contains(resource.name))
};

@id("rule.revoke")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"rule.revoke",
  resource is Nessa::Tool
);

@id("rule.list")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"rule.list",
  resource is Nessa::Tool
);

@id("nessa.own-history")
permit (
  principal,
  action == Nessa::Action::"call.own",
  resource is Nessa::OwnCall
)
when {
  resource.server == "nessa-agents" &&
  ["read_transcript", "search_transcript", "read_attachment"].contains(resource.tool) &&
  resource.readable &&
  !(resource.arguments.contains("threadId"))
};

@id("nessa.harmless")
permit (
  principal is Nessa::Owner,
  action == Nessa::Action::"call.own",
  resource is Nessa::OwnCall
)
when {
  context.ownerPresent &&
  resource.readable &&
  (
    (
      resource.server == "nessa-agents" &&
      [
        "read_window",
        "arrange_window",
        "show_panel_tab",
        "open_thread",
        "focus_pane",
        "close_pane"
      ].contains(resource.tool)
    ) ||
    (resource.server == "nessa-bookmarks" && resource.tool == "list_bookmarks") ||
    (resource.server == "nessa-secrets" && resource.tool == "ask_for_secret") ||
    (resource.server == "nessa-workflows" && resource.tool == "list_schedules") ||
    (
      resource.server == "nessa-workflows" &&
      resource.tool == "schedule_message" &&
      ["text", "inMinutes", "at", "name"].containsAll(resource.arguments)
    )
  )
};

@id("review.full_access")
permit (
  principal,
  action == Nessa::Action::"review.skip",
  resource is Nessa::Session
)
when { resource.approvalMode == "full" };
