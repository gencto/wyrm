import 'package:equatable/equatable.dart';
import 'package:flutter/widgets.dart' show Locale;
import 'package:localization/localization.dart';

import 'studio_frame.dart';

// The menu of Studio's icon in the system tray (docs/studio.md §7.9): what
// it holds, in its order, with its words. The app turns these lines into
// the platform's menu and does what a picked item names.

/// What an item of the tray's menu does.
sealed class TrayPick extends Equatable {
  const TrayPick();

  @override
  List<Object?> get props => const [];
}

/// Shows Studio's window.
final class TrayOpenStudio extends TrayPick {
  const TrayOpenStudio();
}

/// Shows Studio's window at [tab].
final class TrayOpenWorkspace extends TrayPick {
  const TrayOpenWorkspace(this.tab);

  final WorkspaceTab tab;

  @override
  List<Object?> get props => [tab];
}

/// Opens the preview window of the project [id], titled [title].
final class TrayOpenProject extends TrayPick {
  const TrayOpenProject(this.id, this.title);

  final String id;
  final String title;

  @override
  List<Object?> get props => [id, title];
}

/// Quits Studio.
final class TrayQuit extends TrayPick {
  const TrayQuit();
}

/// One line of the tray's menu.
sealed class TrayLine extends Equatable {
  const TrayLine();
}

/// An item: [pick] is what it does; an item without one is a heading.
final class TrayItem extends TrayLine {
  const TrayItem({required this.label, this.pick, this.enabled = true});

  final String label;
  final TrayPick? pick;

  /// A heading, or an item that needs a session while there is none, is
  /// shown and cannot be picked.
  final bool enabled;

  @override
  List<Object?> get props => [label, pick, enabled];
}

/// A line between two groups.
final class TraySeparator extends TrayLine {
  const TraySeparator();

  @override
  List<Object?> get props => const [];
}

/// A project the tray's menu names.
final class TrayProjectVm extends Equatable {
  const TrayProjectVm({required this.id, required this.title});

  final String id;
  final String title;

  @override
  List<Object?> get props => [id, title];
}

/// The lines of the tray's menu: *Open WYRM Studio*, the workspaces of the
/// rail, the [projects] (the first ones kept, as the state gives them), and
/// *Quit*. Without a session ([signedIn] false) a workspace and a project
/// cannot be picked: the log-in page is the only one there is.
List<TrayLine> trayMenu({
  required bool signedIn,
  required List<TrayProjectVm> projects,
}) {
  final s = S.current;
  return [
    TrayItem(label: s.trayOpenStudio, pick: const TrayOpenStudio()),
    const TraySeparator(),
    for (final t in WorkspaceTab.values)
      TrayItem(label: t.label, pick: TrayOpenWorkspace(t), enabled: signedIn),
    const TraySeparator(),
    TrayItem(label: s.trayProjects, enabled: false),
    if (projects.isEmpty)
      TrayItem(label: s.trayNoProjects, enabled: false)
    else
      for (final p in projects)
        TrayItem(
          label: p.title,
          pick: TrayOpenProject(p.id, p.title),
          enabled: signedIn,
        ),
    const TraySeparator(),
    TrayItem(label: s.trayQuit, pick: const TrayQuit()),
  ];
}

/// The tray is drawn outside the app's widgets, so nothing loads its words
/// for it: they are loaded for [locale] before its menu is built (at the
/// start, and when the language changes).
Future<void> loadTrayWords(String locale) => S.load(Locale(locale));

/// The words over the tray's icon.
String trayTooltip() => S.current.trayTooltip;

/// The one item of a preview window's own menu (a right click on its
/// header): the window stays over the others and comes to the front
/// active when it opens.
String previewFocusLabel() => S.current.previewKeepInFocus;
