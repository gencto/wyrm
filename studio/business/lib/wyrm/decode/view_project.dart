import 'dart:convert';

import '../views/view_project.dart';

/// Reads the manifest of a view project (docs/design/specs/genui-views.md
/// §3.3, `wyrm_views: 1`, our own JSON) into a [ViewProject]; throws a
/// [FormatException] that says what is wrong.
ViewProject viewProjectOf(String text) {
  final j = jsonDecode(text);
  if (j is! Map<String, Object?> || j['wyrm_views'] != 1) {
    throw const FormatException('Not a `wyrm_views: 1` manifest.');
  }
  final pages = [
    for (final p in j['pages'] as List? ?? const [])
      if (p case {
        'id': final String id,
        'doc': final String doc,
      })
        ViewPageDef(
          id: id,
          title: p['title'] as String? ?? id,
          doc: doc,
          params: {
            if (p['params'] case final Map<String, Object?> ps)
              for (final e in ps.entries)
                if (e.value case {'under': final String under}) e.key: under,
          },
        ),
  ];
  if (pages.isEmpty) {
    throw const FormatException('The manifest has no pages.');
  }
  ViewNavDef nav(Object? n) => switch (n) {
    {'page': final String page, 'each': final String each} => ViewNavDef(
      page: page,
      each: each,
    ),
    {'page': final String page} => ViewNavDef(page: page),
    {'label': final String label, 'children': final List<Object?> items} =>
      ViewNavDef(label: label, children: items.map(nav).toList()),
    {'label': final String label, 'children': final Map<String, Object?> c} =>
      ViewNavDef(
        label: label,
        page: c['page'] as String?,
        each: c['each'] as String?,
      ),
    _ => throw FormatException('A menu item is not read: $n'),
  };
  final kiosk = j['kiosk'];
  return ViewProject(
    id: j['id'] as String? ?? '',
    title: j['title'] as String? ?? '',
    home: j['home'] as String? ?? pages.first.id,
    pages: pages,
    nav: [for (final n in j['nav'] as List? ?? const []) nav(n)],
    rotate: [
      if (kiosk case {'rotate': final List<Object?> r})
        for (final e in r)
          if (e is String) e,
    ],
    everySeconds: switch (kiosk) {
      {'every_s': final int s} => s,
      _ => 20,
    },
  );
}
