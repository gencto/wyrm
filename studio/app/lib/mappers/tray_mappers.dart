import 'package:models/view_project_entry.dart';
import 'package:ui/shell/tray_menu.dart';

/// A kept project as the tray's menu names it (docs/studio.md §7.9).
extension ViewProjectEntryTray on ViewProjectEntry {
  TrayProjectVm get tray => TrayProjectVm(id: id, title: title);
}
