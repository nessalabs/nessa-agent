// May this chat use the browser on this site? The allowlist, agent access,
// and whether this gateway is local are facts on the context. A shared chat
// is a Grant and is refused below. Asking the person is not a denial of use;
// that question is browser.skipReview.

// The organization's agent access is on, and the site is on the allowlist.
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

// Agent access is the local gateway only, and this gateway is that one.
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

// A shared chat does not use the browser.
@id("browser.use.shared_chat")
forbid (
  principal is Nessa::Grant,
  action == Nessa::Action::"browser.use",
  resource is Nessa::Site
);

// A full-access chat may read without a card. Navigate and act are not in
// the set, so full access does not skip their card.
@id("browser.skip_review.full_read")
permit (
  principal,
  action == Nessa::Action::"browser.skipReview",
  resource is Nessa::BrowserTool
)
when {
  context.approvalMode == "full" &&
  ["browser_tabs", "browser_read", "browser_screenshot"].contains(resource.name)
};

// A shared chat does not skip a review.
@id("browser.skip_review.shared_chat")
forbid (
  principal is Nessa::Grant,
  action == Nessa::Action::"browser.skipReview",
  resource is Nessa::BrowserTool
);
