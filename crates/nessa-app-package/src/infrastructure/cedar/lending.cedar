@id("lent_tool.everything")
permit (
  principal is NessaLentTool::ChatAgent,
  action == NessaLentTool::Action::"use",
  resource is NessaLentTool::Tool
)
when { resource.viewLends == "everything" };

@id("lent_tool.reading")
permit (
  principal is NessaLentTool::ChatAgent,
  action == NessaLentTool::Action::"use",
  resource is NessaLentTool::Tool
)
when
{
  resource.viewLends == "reading" &&
  resource has access &&
  resource.access == "read"
};
