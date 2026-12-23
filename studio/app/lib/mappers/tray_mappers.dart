import 'package:business/redux/views/models/views_state.dart';
import 'package:models/view_project_entry.dart';
import 'package:ui/shell/tray_menu.dart';

/// A kept project as the tray's menu names it (docs/studio.md §7.9).
extension ViewProjectEntryTray on ViewProjectEntry {
  /// [sharing]: Studio serves its published views now.
  TrayProjectVm trayOf({required bool sharing}) =>
      TrayProjectVm(id: id, title: title, shared: sharing && isServed);

  /// A browser gets it while the views are shared.
  bool get isServed => published != null && !withdrawn;
}

/// Whose browsers can open a view now: nobody's while the server does not
/// run or nothing is published.
TraySharing traySharingOf(ViewsState v) =>
    v.share.port == null || !v.projects.any((p) => p.isServed)
    ? .off
    : v.share.network
    ? .network
    : .here;
