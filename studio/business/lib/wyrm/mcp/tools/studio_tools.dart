import '../studio_tool.dart';
import 'catalog_tool.dart';
import 'draft_check_tool.dart';
import 'draft_status_tool.dart';
import 'draft_tool.dart';
import 'open_tool.dart';
import 'project_read_tool.dart';
import 'projects_tool.dart';
import 'screenshot_tool.dart';
import 'settings_set_tool.dart';
import 'settings_tool.dart';
import 'status_tool.dart';

/// The tools of Studio's MCP server (ADR 0079), in the order a client
/// lists them. A new one is a value of `McpToolId`, a class beside these
/// and a line here: the front, the checks of who may call and the list of
/// calls take it from there.
List<StudioTool> studioTools() => [
  const StatusTool(),
  const CatalogTool(),
  const ProjectsTool(),
  ProjectReadTool(),
  const DraftCheckTool(),
  const DraftTool(),
  const DraftStatusTool(),
  const OpenTool(),
  const SettingsTool(),
  const SettingsSetTool(),
  const ScreenshotTool(),
];
