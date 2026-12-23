import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_change.dart';
import 'package:models/json_value.dart';
import 'package:wyrm_client/wyrm_client.dart' show VArray, Value;

import '../mappers/values.dart';
import '../views/view_project.dart';
import 'artifact_decl.dart';
import 'view_doc.dart';
import 'view_project.dart';

// The texts of a view project as an accepted draft changes them (ADR 0058,
// amendment 2): the manifest and the pages' documents, edited as JSON so
// that everything a draft does not name stays as it was.

/// The permission a person gives an HTML page in Studio, bound to the bytes
/// of its file.
const _permission = 'allowWrites';

/// The manifest of a new project with no page yet.
String newManifestText({required String id, required String title}) =>
    jsonEncode({'wyrm_views': 1, 'id': id, 'title': title});

/// One page of a manifest, as the manifest writes it.
final class ManifestPage {
  const ManifestPage({required this.id, required this.file, this.html = false});

  final String id;

  /// Its document, or the HTML file it is.
  final String file;
  final bool html;
}

/// A project's manifest being changed: each edit writes the fields it
/// names and keeps the others.
final class ManifestEdit {
  ManifestEdit._(this._json);

  /// Null when [text] is no manifest.
  static ManifestEdit? of(String text) {
    try {
      return switch (jsonDecode(text)) {
        final Map<String, Object?> j when j['wyrm_views'] == 1 =>
          ManifestEdit._(j),
        _ => null,
      };
    } on FormatException {
      return null;
    }
  }

  Map<String, Object?> _json;

  String get text => jsonEncode(_json);

  Iterable<Map<String, Object?>> get _pages => switch (_json['pages']) {
    final List<Object?> l => l.whereType<Map<String, Object?>>(),
    _ => const [],
  };

  List<ManifestPage> get pages => [
    for (final p in _pages) ?_pageOf(p),
  ];

  static ManifestPage? _pageOf(Map<String, Object?> p) => switch (p) {
    {'id': final String id, 'kind': htmlPageKind, 'file': final String file} =>
      ManifestPage(id: id, file: file, html: true),
    {'id': final String id, 'doc': final String doc} when p['kind'] == null =>
      ManifestPage(id: id, file: doc),
    _ => null,
  };

  void _set(String name, Object? value) => _json = {..._json, name: value};

  void _edit(String id, Map<String, Object?> Function(Map<String, Object?>) f) {
    _set('pages', [
      for (final p in _pages)
        if (p['id'] == id) f(p) else p,
    ]);
  }

  /// The project's name.
  void named(String title) => _set('title', title);

  /// The page shown first.
  void opensAt(String page) => _set('home', page);

  /// The title of the page [id].
  void titled(String id, String title) =>
      _edit(id, (p) => {...p, 'title': title});

  /// One more page of the document [doc].
  void addPage(String id, {required String title, required String doc}) =>
      _set('pages', [
        ..._pages,
        {'id': id, 'title': title, 'doc': doc},
      ]);

  /// One more page that is the HTML file of [a]. It sets nothing until a
  /// person allows it.
  void addArtifact(String id, ArtifactDraftChange a) => _set('pages', [
    ..._pages,
    {
      'id': id,
      'title': a.title,
      'kind': htmlPageKind,
      'file': a.file,
      ..._declared(a),
    },
  ]);

  /// The page [id], an HTML file that [a] replaces, declared as [a] says;
  /// a permission it had was for the bytes before.
  void replaceArtifact(String id, ArtifactDraftChange a) =>
      _edit(id, (p) => {..._undeclared(p), 'title': a.title, ..._declared(a)});

  /// An item of the menu for the page [id].
  void addToMenu(String id) => _set('nav', [
    if (_json['nav'] case final List<Object?> l) ...l,
    {'page': id},
  ]);

  /// The menu is [nav]; only what a menu holds is taken over.
  void setMenu(JsonList nav) {
    final next = manifestWithNav(text, menuOf(nav));
    if (next != null) {
      _json = jsonDecode(next) as Map<String, Object?>;
    }
  }
}

/// The entries of the menu [nav], which [readsAsViewNav] took.
List<ViewNavDef> menuOf(JsonList nav) => viewNavOf(nav.raw);

Map<String, Object?> _declared(ArtifactDraftChange a) => {
  if (a.reads.isNotEmpty) 'reads': a.reads.unlock,
  if (a.writes.isNotEmpty) 'writes': a.writes.unlock,
  if (a.queries.isNotEmpty) 'queries': a.queries.unlock,
};

Map<String, Object?> _undeclared(Map<String, Object?> m) => {
  for (final e in m.entries)
    if (!const {'reads', 'writes', 'queries', _permission}.contains(e.key))
      e.key: e.value,
};

/// The HTML files the parts of the document [text] place.
Set<String> placedArtifactsOf(String text) => {
  for (final c in parseViewDoc(text).components.values)
    if (c.entries case {
      'component': artifactPart,
      'file': final String file,
    })
      file,
};

/// The document [text] with every part that places the file of [a]
/// declared as [a] says, and with no permission; the same text when none
/// does.
String withArtifactDeclared(String text, ArtifactDraftChange a) => _mapParts(
  text,
  (c) => c['component'] == artifactPart && c['file'] == a.file
      ? {..._undeclared(c), ..._declared(a)}
      : c,
);

/// The document [text] of a draft with the permissions the person gave in
/// the document it replaces ([was]), and no other: a part keeps one only
/// while it is the same part, on the same file, that would write the same
/// keys. The files [replaced] by the same draft are other bytes.
String withOwnPermissions(
  String text, {
  String? was,
  Set<String> replaced = const {},
}) {
  final given = was == null
      ? const <String, JsonMap>{}
      : parseViewDoc(was).components;
  return _mapParts(_without(text), (c) {
    final id = c['id'];
    final old = given[id is String ? id : '']?.entries;
    final allowed = old?[_permission];
    return allowed != null &&
            old?['component'] == artifactPart &&
            c['component'] == artifactPart &&
            c['file'] == old?['file'] &&
            !replaced.contains(c['file']) &&
            JsonValue.tryOf(c['writes']) == JsonValue.tryOf(old?['writes'])
        ? {...c, _permission: allowed}
        : c;
  });
}

/// Whether [text] carries a permission its replacement [own]
/// ([withOwnPermissions]) does not: the author asks for one.
bool asksPermission(String text, String own) =>
    !_permissionsIn(own).containsAll(_permissionsIn(text));

/// Every permission of the document [text], with the part it is in.
Set<String> _permissionsIn(String text) {
  final out = <String>{};
  void walk(Object? v, String at) {
    switch (v) {
      case final Map<String, Object?> m:
        final here = switch (m['id']) {
          final String id => id,
          _ => at,
        };
        for (final e in m.entries) {
          if (e.key == _permission) {
            out.add('$here ${jsonEncode(e.value)}');
          } else {
            walk(e.value, here);
          }
        }
      case final List<Object?> l:
        for (final e in l) {
          walk(e, at);
        }
    }
  }

  for (final line in const LineSplitter().convert(text)) {
    walk(_json(line), '');
  }
  return out;
}

String _without(String text) =>
    _mapLines(text, (m) => _strip(m)! as Map<String, Object?>);

Object? _strip(Object? v) => switch (v) {
  final Map<String, Object?> m => {
    for (final e in m.entries)
      if (e.key != _permission) e.key: _strip(e.value),
  },
  final List<Object?> l => [for (final e in l) _strip(e)],
  _ => v,
};

String _mapParts(
  String text,
  Map<String, Object?> Function(Map<String, Object?> part) f,
) => _mapLines(
  text,
  (m) => switch (m['updateComponents']) {
    {'components': final List<Object?> all} && final Map<String, Object?> up =>
      {
        ...m,
        'updateComponents': {
          ...up,
          'components': [
            for (final c in all)
              if (c is Map<String, Object?>) f(c) else c,
          ],
        },
      },
    _ => m,
  },
);

/// [text] with [f] done to each message; a line [f] leaves as it was keeps
/// its very text.
String _mapLines(
  String text,
  Map<String, Object?> Function(Map<String, Object?> message) f,
) {
  var changed = false;
  final lines = [
    for (final line in text.split('\n'))
      switch (_json(line)) {
        final Map<String, Object?> m => () {
          final next = f(m);
          if (JsonValue.tryOf(next) == JsonValue.tryOf(m)) {
            return line;
          }
          changed = true;
          return jsonEncode(next);
        }(),
        _ => line,
      },
  ];
  return changed ? lines.join('\n') : text;
}

Object? _json(String line) {
  try {
    return line.trim().isEmpty ? null : jsonDecode(line);
  } on FormatException {
    return null;
  }
}

/// The parts of two documents that differ, by their ids.
final class PartsDiff {
  const PartsDiff({
    this.added = const {},
    this.removed = const {},
    this.changed = const {},
    this.rest = false,
  });

  /// From the document [was] (null: there was none) to [now].
  factory PartsDiff.of(String? was, String now) {
    final before = was == null ? null : parseViewDoc(was);
    final after = parseViewDoc(now);
    final a = before?.components ?? const <String, JsonMap>{};
    final b = after.components;
    return PartsDiff(
      added: {...b.keys.where((k) => !a.containsKey(k))},
      removed: {...a.keys.where((k) => !b.containsKey(k))},
      changed: {
        for (final e in b.entries)
          if (a[e.key] case final old? when old != e.value) e.key,
      },
      rest: before != null && _rest(before) != _rest(after),
    );
  }

  /// Everything of the messages but the components they carry: the surface
  /// and its settings, and what stands around the lists.
  static ISet<JsonMap> _rest(ViewDoc doc) => {
    for (final m in doc.messages)
      switch (m.fields['updateComponents']) {
        final JsonMap up => JsonMap.fields(
          m.fields.add(
            'updateComponents',
            JsonMap.fields(up.fields.remove('components')),
          ),
        ),
        _ => m,
      },
  }.lock;

  final Set<String> added;
  final Set<String> removed;
  final Set<String> changed;

  /// The document differs in more than its parts.
  final bool rest;
}

/// The definition of a flow's draft as the engine takes it: [def] under the
/// id [id] and the version after [base]. A block of it that has no place
/// keeps the one it has in [layout], the layout of the flow on the broker.
Map<String, Object?> flowDefOf(
  JsonMap def,
  String id, {
  required int base,
  Map<String, Object?> layout = const {},
}) {
  final json = def.entries;
  final (nodes, own) = (json['nodes'], json['layout']);
  final ids = nodes is Map<String, Object?>
      ? nodes.keys.toSet()
      : const <String>{};
  return {
    ...json,
    'id': id,
    'version': base + 1,
    if (own is Map<String, Object?>? && (own != null || layout.isNotEmpty))
      'layout': {
        for (final e in layout.entries)
          if (ids.contains(e.key.split('~').first)) e.key: e.value,
        ...?own,
      },
  };
}

/// The id the definition [def] names itself; null when it names none.
String? flowIdIn(JsonMap def) => switch (def.fields['id']) {
  JsonText(:final text) => text,
  _ => null,
};

/// The ids of the blocks of [def] with what each holds.
IMap<String, JsonValue> flowNodesOf(JsonMap def) =>
    switch (def.fields['nodes']) {
      JsonMap(:final fields) => fields,
      _ => const IMapConst({}),
    };

/// The newest definition among the versions a flow's `history` answered;
/// null when there is none, or it is no JSON map.
JsonMap? newestDefOf(Value history) => switch (history) {
  VArray(v: [..., final last]) => switch (JsonValue.tryOf(toDart(last))) {
    final JsonMap def => def,
    _ => null,
  },
  _ => null,
};

/// Where the blocks of [def] stand, as its `layout` says it.
Map<String, Object?> flowLayoutOf(JsonMap? def) =>
    switch (def?.fields['layout']) {
      final JsonMap layout => layout.entries,
      _ => const {},
    };

/// The version [def] says it is; 0 when there is none.
int flowVersionOf(JsonMap? def) => switch (def?.fields['version']) {
  JsonNumber(:final value) => value.toInt(),
  _ => 0,
};
