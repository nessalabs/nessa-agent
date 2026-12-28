
@id("app.own_server")
permit (
  principal is Nessa::App,
  action == Nessa::Action::"app.reach",
  resource is Nessa::McpServer
)
when { resource == principal.server };

@id("app.other_server")
forbid (
  principal is Nessa::App,
  action == Nessa::Action::"app.reach",
  resource is Nessa::McpServer
)
when { resource != principal.server };

@id("app.visible_tool")
permit (
  principal is Nessa::App,
  action == Nessa::Action::"app.callTool",
  resource is Nessa::McpTool
)
when { resource.server == principal.server && resource.visibleToApp };

@id("app.other_server_tool")
forbid (
  principal is Nessa::App,
  action == Nessa::Action::"app.callTool",
  resource is Nessa::McpTool
)
when { resource.server != principal.server };

@id("app.message_full_access")
permit (
  principal is Nessa::App,
  action == Nessa::Action::"app.sendUnreviewed",
  resource is Nessa::McpServer
)
when { resource == principal.server && context.approvalMode == "full" };

@id("app.message_trusted_app")
permit (
  principal is Nessa::App,
  action == Nessa::Action::"app.sendUnreviewed",
  resource is Nessa::McpServer
)
when { resource == principal.server && context.trustedApp };
