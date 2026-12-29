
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

@id("history.read_own")
permit (
  principal,
  action == Nessa::Action::"history.read_own",
  resource is Nessa::HistoryRead
)
when {
  resource.server == "nessa-agents" &&
  ["read_transcript", "search_transcript", "read_attachment"].contains(resource.tool) &&
  !resource.namesAChat
};

@id("review.full_access")
permit (
  principal,
  action == Nessa::Action::"review.skip",
  resource is Nessa::Session
)
when { resource.approvalMode == "full" };
