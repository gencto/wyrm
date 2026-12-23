/// The tools of Studio's MCP server (ADR 0079).
enum McpToolId {
  status('studio_status'),
  catalog('studio_catalog'),
  projects('studio_projects'),
  projectRead('studio_project_read'),
  draftCheck('studio_draft_check'),
  draft('studio_draft'),
  draftStatus('studio_draft_status'),
  open('studio_open'),
  settings('studio_settings'),
  settingsSet('studio_settings_set'),
  screenshot('studio_screenshot');

  const McpToolId(this.wire);

  /// Its name on the wire.
  final String wire;
}
