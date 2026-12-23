import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/foundation.dart';
import 'package:models/view_project_entry.dart';
import 'package:nativeapi/nativeapi.dart' as na;
import 'package:nativeapi_flutter/nativeapi_flutter.dart' show ImageAsset;
import 'package:ui/shell/tray_menu.dart';

import '../mappers/shell_mappers.dart';
import '../mappers/tray_mappers.dart';
import '../navigation/go_action.dart';
import 'preview_windows.dart';
import 'window.dart';

/// Studio's icon in the system tray (docs/studio.md §7.9; owner,
/// 2026-12-02): closing the window keeps Studio running there, as Docker
/// Desktop does. A click shows the window; a right click opens the menu of
/// [trayMenu]: the workspaces, the first projects kept (each opens its
/// preview window) and *Quit*. The menu is built again when what it names
/// changes: the session, the projects, whether they are shared, the
/// language.
final class StudioTray {
  StudioTray._(this._store, this._previews, this._icon);

  final Store<AppState> _store;
  final PreviewWindows _previews;
  final na.TrayIcon _icon;
  StreamSubscription<_Named>? _changes;

  /// The icon's image: the logo's beads, drawn as a template on macOS.
  static const _image = 'assets/tray/tray_icon@2x.png';

  /// [_image]'s size in points (it is drawn at twice that).
  static const _imageSize = na.Size(width: 32, height: 18);

  /// Puts the icon in the tray; null where the desktop has no tray.
  static Future<StudioTray?> install(
    Store<AppState> store,
    PreviewWindows previews,
  ) async {
    if (kIsWeb || !na.TrayManager.instance.isSupported()) {
      return null;
    }
    final icon = na.TrayIcon.create();
    if (icon == null) {
      return null;
    }
    icon
      ..icon = ImageAsset.fromAsset(_image)
      ..isIconTemplate = true
      ..iconSize = _imageSize
      ..setContextMenuTrigger(na.ContextMenuTrigger.rightClicked);
    final tray = StudioTray._(store, previews, icon);
    icon.addListener(tray._onIcon);
    await tray._build(_Named.of(store.state));
    tray._changes = store.onChange
        .map(_Named.of)
        .distinct()
        .listen(tray._build);
    return tray;
  }

  Future<void> dispose() async {
    await _changes?.cancel();
    _icon.dispose();
  }

  void _onIcon(na.TrayIconEvent event) {
    if (event is na.TrayIconClickedEvent) {
      showStudioWindow();
    }
  }

  /// The menu in the language on screen.
  Future<void> _build(_Named named) async {
    await loadTrayWords(named.locale);
    _icon.setTooltip(trayTooltip(named.sharing));
    final menu = na.Menu.create();
    if (menu == null) {
      return;
    }
    for (final line in trayMenu(
      signedIn: named.signedIn,
      sharing: named.sharing,
      projects: [
        for (final p in named.projects)
          p.trayOf(sharing: named.sharing != .off),
      ],
    )) {
      switch (line) {
        case TraySeparator():
          menu.addSeparator();
        case TrayItem(:final label, :final pick, :final enabled):
          final item = na.MenuItem.createWithLabelAndType(
            label,
            na.MenuItemType.normal,
          );
          if (item == null) {
            continue;
          }
          item.isEnabled = enabled && pick != null;
          if (pick != null) {
            item.addListener((event) async {
              if (event is na.MenuItemClickedEvent) {
                await _pick(pick);
              }
            });
          }
          menu.addItem(item);
      }
    }
    _icon.setContextMenu(menu);
  }

  Future<void> _pick(TrayPick pick) async {
    switch (pick) {
      case TrayOpenStudio():
        showStudioWindow();
      case TrayOpenWorkspace(:final tab):
        showStudioWindow();
        await _store.dispatchAndWait(GoAction.workspace(tab.workspace));
      case TrayOpenProject(:final id, :final title):
        await _previews.open(id, title);
      case TrayQuit():
        quitStudio();
    }
  }
}

/// What the tray's menu names: built again when it changes.
final class _Named extends Equatable {
  const _Named({
    required this.signedIn,
    required this.projects,
    required this.locale,
    required this.sharing,
  });

  factory _Named.of(AppState state) => _Named(
    signedIn: SelectSession(state).isAvailable,
    projects: SelectViews(state).firstProjects,
    locale: SelectLanguage(state).locale,
    sharing: traySharingOf(state.views),
  );

  final bool signedIn;
  final IList<ViewProjectEntry> projects;

  /// The words of the menu follow the language on screen.
  final String locale;

  /// Whether a browser can open one of the projects now.
  final TraySharing sharing;

  @override
  List<Object?> get props => [signedIn, projects, locale, sharing];
}
