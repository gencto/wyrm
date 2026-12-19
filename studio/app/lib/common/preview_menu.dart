import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:desktop_multi_window/desktop_multi_window.dart';
import 'package:logging/logging.dart';
import 'package:models/preview_call.dart';
import 'package:nativeapi/nativeapi.dart' as na;
import 'package:ui/shell/tray_menu.dart';

/// A preview window's own menu (docs/studio.md §7.9; owner, 2026-12-05): a
/// right click on the project's header opens it, with one item, *Keep in
/// focus*. By default a preview opens behind the work in hand and stays a
/// window like any other; kept in focus, it stays over the other windows
/// and comes to the front active when it opens. The main engine keeps the
/// choice per project and applies it to the window.
///
/// It lives in the preview's engine, which knows its project and the
/// choice from the handoff ([setUpPreviewMenu]).
final class _PreviewMenu {
  String? project;
  var focused = false;
}

final _menu = _PreviewMenu();

final _log = Logger('studio.preview');

const _main = WindowMethodChannel(
  previewChannel,
  mode: ChannelMode.unidirectional,
);

/// In a preview window's engine: the menu is for [project], kept in focus
/// when [focused].
void setUpPreviewMenu(String project, {required bool focused}) {
  _menu
    ..project = project
    ..focused = focused;
}

/// Opens the preview's menu at the pointer.
void showPreviewMenu() {
  if (_menu.project == null) {
    return;
  }
  final menu = na.Menu.create();
  final item = na.MenuItem.createWithLabelAndType(
    previewFocusLabel(),
    na.MenuItemType.checkbox,
  );
  final at = na.PositioningStrategy.cursorPosition();
  if (menu == null || item == null || at == null) {
    return;
  }
  item
    ..state = _menu.focused ? .checked : .unchecked
    ..addListener((event) {
      if (event is na.MenuItemClickedEvent) {
        _turn().ignore();
      }
    });
  menu
    ..addItem(item)
    ..open(at, na.Placement.bottomStart);
}

/// Turns *Keep in focus*: the main engine keeps the choice and applies it.
Future<void> _turn() async {
  final project = _menu.project;
  if (project == null) {
    return;
  }
  final on = !_menu.focused;
  try {
    await _main.invokeMethod<void>(
      PreviewCall.focus.wire,
      PreviewFocus(id: project, on: on).toWire(),
    );
    _menu.focused = on;
  } on Object catch (e) {
    _log.warning('preview $project: focus not turned: $e');
  }
}
