import 'dart:convert';

import 'package:models/view_artifact.dart';

import '../artifacts/artifact_rules.dart';
import '../views/view_project.dart';
import 'artifact_decl.dart';

/// Whether [text] is meant as a project manifest (a JSON object with
/// `wyrm_views`), whether it reads or not: the views lab puts such a text
/// in the project's manifest, any other in the page on screen.
bool isViewManifestText(String text) {
  try {
    return switch (jsonDecode(text)) {
      final Map<String, Object?> j => j.containsKey('wyrm_views'),
      _ => false,
    };
  } on FormatException {
    return false;
  }
}

/// Whether [text] reads as a project manifest ([viewProjectOf]).
bool readsAsViewProject(String text) {
  try {
    viewProjectOf(text);
    return true;
  } on FormatException {
    return false;
  }
}

/// Reads the manifest of a view project (docs/design/specs/genui-views.md
/// §3.3, `wyrm_views: 1`, our own JSON) into a [ViewProject]; throws a
/// [FormatException] that says what is wrong.
///
/// The manifest [text] with the menu [nav]; null when [text] is no
/// manifest.
String? manifestWithNav(String text, List<ViewNavDef> nav) {
  final Object? json;
  try {
    json = jsonDecode(text);
  } on FormatException {
    return null;
  }
  if (json is! Map<String, Object?>) {
    return null;
  }
  Object navJson(ViewNavDef n) {
    final (page, label, each) = (n.page, n.label, n.each);
    if (label == null) {
      return {'page': ?page, 'each': ?each};
    }
    return {
      'label': label,
      'children': page != null && each != null
          ? {'page': page, 'each': each}
          : [for (final c in n.children) navJson(c)],
    };
  }

  return jsonEncode({
    ...json,
    'nav': [for (final n in nav) navJson(n)],
  });
}

/// The manifest [text] with one more page (and its item in the menu);
/// null when [text] is no manifest.
String? manifestWithPage(
  String text, {
  required String id,
  required String title,
  required String doc,
  ViewArtifact? artifact,
}) {
  final Object? json;
  try {
    json = jsonDecode(text);
  } on FormatException {
    return null;
  }
  if (json is! Map<String, Object?>) {
    return null;
  }
  final manifest = json;
  List<Object?> list(String name) => switch (manifest[name]) {
    final List<Object?> l => l,
    _ => const [],
  };
  return jsonEncode({
    ...manifest,
    'pages': [
      ...list('pages'),
      if (artifact == null)
        {'id': id, 'title': title, 'doc': doc}
      else
        {
          'id': id,
          'title': title,
          'kind': htmlPageKind,
          ...viewArtifactJson(artifact),
        },
    ],
    'nav': [
      ...list('nav'),
      {'page': id},
    ],
  });
}

/// The manifest [text] with the HTML page [id] as [artifact]; null when
/// [text] is no manifest.
String? manifestWithArtifact(String text, String id, ViewArtifact artifact) {
  final Object? json;
  try {
    json = jsonDecode(text);
  } on FormatException {
    return null;
  }
  if (json is! Map<String, Object?>) {
    return null;
  }
  const declared = {'file', 'reads', 'writes', 'queries', 'allowWrites'};
  return jsonEncode({
    ...json,
    'pages': [
      for (final p in _list(json['pages']))
        if (p is Map<String, Object?> &&
            p['id'] == id &&
            p['kind'] == htmlPageKind)
          {
            for (final e in p.entries)
              if (!declared.contains(e.key)) e.key: e.value,
            ...viewArtifactJson(artifact),
          }
        else
          p,
    ],
  });
}

/// The manifest [text] under another [id] and [title] (a project made from
/// a template). A text that is no JSON object is returned as it is.
String renamedViewManifest(
  String text, {
  required String id,
  required String title,
}) {
  final Object? json;
  try {
    json = jsonDecode(text);
  } on FormatException {
    return text;
  }
  return json is Map<String, Object?>
      ? jsonEncode({...json, 'id': id, 'title': title})
      : text;
}

/// A field of another type than the manifest's (`"pages": "x"`) reads as
/// missing, never as a cast error.
ViewProject viewProjectOf(String text) {
  final j = jsonDecode(text);
  if (j is! Map<String, Object?> || j['wyrm_views'] != 1) {
    throw const FormatException('Not a `wyrm_views: 1` manifest.');
  }
  final pages = [
    for (final p in _list(j['pages']))
      if (p case {'id': final String id} && final Map<String, Object?> p)
        if (_fileOf(p) case final file?)
          ViewPageDef(
            id: id,
            title: _str(p['title']) ?? id,
            doc: file.name,
            artifact: file.artifact,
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
  final kiosk = j['kiosk'];
  return ViewProject(
    id: _str(j['id']) ?? '',
    title: _str(j['title']) ?? '',
    home: _str(j['home']) ?? pages.first.id,
    pages: pages,
    nav: [for (final n in _list(j['nav'])) _nav(n)],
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

/// The file of a page of the manifest, and what it is.
final class _PageFile {
  const _PageFile(this.name, [this.artifact]);

  final String name;
  final ViewArtifact? artifact;
}

/// Null for a page of a kind this Studio does not draw, or without a file.
/// The name of an HTML file is an HTML page's alone: such a file is kept as
/// it is written, so parts under that name would keep an `allowWrites` that
/// nobody gave them ([withoutPermissions]).
_PageFile? _fileOf(Map<String, Object?> page) =>
    switch ((page['kind'], page['doc'])) {
      (null, final String doc) when !isArtifactFile(doc) => _PageFile(doc),
      (htmlPageKind, _) => switch (viewArtifactOf(page)) {
        final a? => _PageFile(a.file, a),
        null => null,
      },
      _ => null,
    };

/// Whether [nav] is the menu of a manifest (its `nav`).
bool readsAsViewNav(List<Object?> nav) {
  try {
    nav.forEach(_nav);
    return true;
  } on FormatException {
    return false;
  }
}

/// The menu [nav] of a manifest; throws a [FormatException] for one that
/// does not read ([readsAsViewNav]).
List<ViewNavDef> viewNavOf(List<Object?> nav) => nav.map(_nav).toList();

ViewNavDef _nav(Object? n) => switch (n) {
  {'page': final String page, 'each': final String each} => ViewNavDef(
    page: page,
    each: each,
  ),
  {'page': final String page} => ViewNavDef(page: page),
  {'label': final String label, 'children': final List<Object?> items} =>
    ViewNavDef(label: label, children: items.map(_nav).toList()),
  {'label': final String label, 'children': final Map<String, Object?> c} =>
    ViewNavDef(
      label: label,
      page: _str(c['page']),
      each: _str(c['each']),
    ),
  _ => throw FormatException('A menu item is not read: $n'),
};

String? _str(Object? v) => v is String ? v : null;

List<Object?> _list(Object? v) => v is List<Object?> ? v : const [];
