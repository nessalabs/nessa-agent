
@id("browser.use.on")
permit (
  principal,
  action == Nessa::Action::"browser.use",
  resource is Nessa::Site
)
when {
  context.agentAccess == "on" &&
  context.allowedSites.contains(resource.host)
};

@id("browser.use.local_gateway")
permit (
  principal,
  action == Nessa::Action::"browser.use",
  resource is Nessa::Site
)
when {
  context.agentAccess == "local" &&
  context.gatewayLocal &&
  context.allowedSites.contains(resource.host)
};

@id("browser.use.shared_chat")
forbid (
  principal is Nessa::Grant,
  action == Nessa::Action::"browser.use",
  resource is Nessa::Site
);

@id("browser.skip_review.full")
permit (
  principal,
  action == Nessa::Action::"browser.skipReview",
  resource is Nessa::BrowserTool
)
when {
  context.approvalMode == "full"
};

@id("browser.skip_review.auto_look")
permit (
  principal,
  action == Nessa::Action::"browser.skipReview",
  resource is Nessa::BrowserTool
)
when {
  context.approvalMode == "auto" &&
  ["browser_tabs", "browser_read", "browser_screenshot", "browser_navigate"].contains(resource.name)
};

@id("browser.skip_review.shared_chat")
forbid (
  principal is Nessa::Grant,
  action == Nessa::Action::"browser.skipReview",
  resource is Nessa::BrowserTool
);
