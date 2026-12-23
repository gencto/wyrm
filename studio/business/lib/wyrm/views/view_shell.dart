import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter/foundation.dart';
import 'package:models/view_alarm_level.dart';
import 'package:models/view_place.dart';

import '../../common/memo.dart';
import '../../redux/views/models/views_state.dart';
import '../keys.dart';
import 'view_now.dart';
import 'view_project.dart';

/// The frame and the menu of a view project around the page on screen
/// (docs/design/specs/genui-views.md §3.3), as the views lab and a
/// preview window draw them: computed once from the state, kept while the
/// parts of the state it reads stay the same.
final class ViewShell {
  const ViewShell({
    required this.title,
    required this.items,
    required this.crumbs,
    required this.alarms,
    required this.alarmText,
    required this.rotation,
    required this.rotationAt,
  });

  final String title;

  /// The menu, as the manifest's `nav` gives it, without the pages the
  /// viewer may not read.
  final IList<ViewNavEntry> items;

  /// `Overview › BACnet devices › d1`: the back stack, the last is the
  /// page shown.
  final IList<String> crumbs;

  /// Active alarms, and the sources of the first three.
  final int alarms;
  final String alarmText;

  /// The pages a kiosk rotates through, and the one shown.
  final int rotation;
  final int rotationAt;
}

/// One entry of a project's menu: a page, or a group of pages.
final class ViewNavEntry {
  const ViewNavEntry({
    required this.label,
    this.link,
    this.selected = false,
    this.badge = const ViewBadge(),
    this.children = const IListConst([]),
  });

  final String label;

  /// What a tap opens: `page`, or `page?param=key`; null for a group.
  final String? link;
  final bool selected;
  final ViewBadge badge;
  final IList<ViewNavEntry> children;
}

/// The active alarms whose source is a key a page reads, or lies under one.
final class ViewBadge {
  const ViewBadge({this.count = 0, this.worst = ViewAlarmLevel.warn});

  final int count;

  /// The worst of them: the badge's colour.
  final ViewAlarmLevel worst;
}

/// The link of [page] with [params]: what a menu item opens, and how a
/// kiosk's rotation names a page.
String viewPageLink(String page, [Map<String, String> params = const {}]) =>
    Uri(
      path: page,
      queryParameters: params.isEmpty ? null : params,
    ).toString();

/// The page a menu link ([viewPageLink]) opens, with its parameters.
ViewPlace viewPlaceOfLink(String link) {
  final uri = Uri.parse(link);
  return ViewPlace(page: uri.path, params: uri.queryParameters.lock);
}

final _last = Memo<ViewShell?>();

/// The shell of the project on screen in [v]; null with *Project* off or a
/// manifest that does not read.
ViewShell? viewShellOf(ViewsState v) {
  final now = viewNow(v);
  return _last.of([
    now,
    v.docs,
    v.grants,
    v.alarms,
    v.children,
    v.stack,
  ], () => _shellOf(v, now));
}

ViewShell? _shellOf(ViewsState v, ViewNow now) {
  final project = now.project;
  final place = now.place;
  if (project == null || place == null) {
    return null;
  }
  final docs = v.docs.unlockView;
  final grants = v.grants.unlockView;

  ViewBadge badge(Set<String> keys) {
    var n = 0;
    var worst = ViewAlarmLevel.warn;
    for (final MapEntry(key: source, value: level) in v.alarms.entries) {
      if (keys.any((k) => keyMatches(k, source) || source.startsWith('$k/'))) {
        n++;
        if (level == .bad) {
          worst = .bad;
        }
      }
    }
    return ViewBadge(count: n, worst: worst);
  }

  ViewNavEntry? item(String page, [Map<String, String> params = const {}]) {
    final def = project.page(page);
    final keys = pageKeys(project, page, docs, params);
    // A page none of whose keys the viewer may read is not in the menu.
    if (def == null || !pageShown(keys, grants)) {
      return null;
    }
    return ViewNavEntry(
      link: viewPageLink(page, params),
      label: params.isEmpty
          ? def.titleFor(params)
          : params.values.first.split('/').last,
      selected:
          place.page == page && mapEquals(place.params.unlockView, params),
      badge: badge(keys),
    );
  }

  ViewNavEntry? entry(ViewNavDef n) {
    final each = n.each;
    final page = n.page;
    if (page != null && each != null) {
      final under = project.page(page)?.params[each];
      return ViewNavEntry(
        label: n.label ?? page,
        children: [
          for (final name in v.children[under ?? ''] ?? const <String>[])
            ?item(page, {each: '$under/$name'}),
        ].lock,
      );
    }
    if (page != null) {
      return item(page);
    }
    return ViewNavEntry(
      label: n.label ?? '',
      children: [for (final c in n.children) ?entry(c)].lock,
    );
  }

  final stack = v.stack.isEmpty ? [place] : v.stack.unlockView;
  final rotate = project.rotate;
  return ViewShell(
    title: project.title,
    items: [for (final n in project.nav) ?entry(n)].lock,
    crumbs: [
      for (final p in stack)
        switch (project.page(p.page)) {
          final def? => [
            for (final n in project.nav)
              if (n.page == p.page && n.each != null) ?n.label,
            def.titleFor(p.params.unlockView),
          ].join(' › '),
          null => p.page,
        },
    ].lock,
    alarms: v.alarms.length,
    alarmText: v.alarms.keys.take(3).join(' · '),
    rotation: rotate.length,
    rotationAt: rotate
        .indexWhere((link) => viewPlaceOfLink(link) == place)
        .clamp(0, rotate.isEmpty ? 0 : rotate.length - 1),
  );
}
