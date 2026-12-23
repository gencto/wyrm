import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';
import 'package:models/view_artifact.dart';

import 'view_doc.dart';

// What a project declares for an HTML page (ADR 0058), read from where it
// is placed: a page of kind `html` of the manifest, or a part `Artifact` of
// an A2UI document. The file may say what it wants; that is copied into the
// project when a person takes the file in, and is no permission by itself.

/// The name of the part that holds an HTML page.
const artifactPart = 'Artifact';

/// The `kind` of a page of the manifest that is an HTML file.
const htmlPageKind = 'html';

IList<String> _texts(Object? v) => switch (v) {
  final List<Object?> l => l.whereType<String>().toIList(),
  _ => const IListConst([]),
};

/// The artifact [json] places, a manifest's page or a part's properties;
/// null when it names no file.
ViewArtifact? viewArtifactOf(Map<String, Object?> json) =>
    switch (json['file']) {
      final String file when file.isNotEmpty => ViewArtifact(
        file: file,
        reads: _texts(json['reads']),
        writes: _texts(json['writes']),
        queries: _texts(json['queries']),
        allowWrites: switch (json['allowWrites']) {
          final String hash => hash,
          _ => null,
        },
      ),
      _ => null,
    };

/// [a] as a manifest or a part writes it.
Map<String, Object> viewArtifactJson(ViewArtifact a) => {
  'file': a.file,
  if (a.reads.isNotEmpty) 'reads': a.reads.unlock,
  if (a.writes.isNotEmpty) 'writes': a.writes.unlock,
  if (a.queries.isNotEmpty) 'queries': a.queries.unlock,
  'allowWrites': ?a.allowWrites,
};

/// The texts [all] as the value of a part's property; null when there are
/// none.
JsonValue? textsProp(IList<String> all) =>
    all.isEmpty ? null : JsonValue.of(all.unlock);

/// [a] with `{name}` in its patterns replaced by `params[name]`.
ViewArtifact filledArtifact(ViewArtifact a, Map<String, String> params) {
  IList<String> fill(IList<String> all) => [
    for (final p in all) filledText(p, params),
  ].lock;
  return params.isEmpty
      ? a
      : a.copyWith(reads: fill(a.reads), writes: fill(a.writes));
}

/// The artifacts of [doc] that are reached from its root, by the id of
/// their part.
Map<String, ViewArtifact> artifactsOf(ViewDoc doc) {
  if (!doc.components.values.any((c) => partTypeOf(c) == artifactPart)) {
    return const {};
  }
  final reached = bindingsOf(doc).reached;
  return {
    for (final e in doc.components.entries)
      if (reached.contains(e.key) && partTypeOf(e.value) == artifactPart)
        e.key: ?viewArtifactOf(e.value.entries),
  };
}

/// Every file the parts of [doc] name, a part nothing shows too.
Iterable<String> artifactFilesOf(ViewDoc doc) => [
  for (final c in doc.components.values)
    if (partTypeOf(c) == artifactPart) ?viewArtifactOf(c.entries)?.file,
];

/// What an HTML file says it wants.
final class ArtifactClaim {
  const ArtifactClaim({
    this.title,
    this.reads = const IListConst([]),
    this.writes = const IListConst([]),
    this.queries = const IListConst([]),
    this.unread = false,
  });

  final String? title;
  final IList<String> reads;
  final IList<String> writes;
  final IList<String> queries;

  /// The file has such a block and it is not a JSON object.
  final bool unread;

  /// The artifact [file] with what it asks for. Setting values stays off:
  /// a person switches it on.
  ViewArtifact placed(String file) => ViewArtifact(
    file: file,
    reads: reads,
    writes: writes,
    queries: queries,
  );
}

final _block = RegExp(
  r'<script\b([^>]*)>([\s\S]*?)</script',
  caseSensitive: false,
);
final _id = RegExp(
  r'''\bid\s*=\s*(?:"wyrm-artifact"|'wyrm-artifact'|wyrm-artifact(?=[\s/]|$))''',
  caseSensitive: false,
);

/// The claim of the file [html], its
/// `<script type="application/json" id="wyrm-artifact">`; an empty one when
/// it has none.
ArtifactClaim artifactClaimOf(String html) {
  final block = _block
      .allMatches(html)
      .where((m) => _id.hasMatch(m[1]!))
      .firstOrNull;
  if (block == null) {
    return const ArtifactClaim();
  }
  final Object? json;
  try {
    json = jsonDecode(block[2]!);
  } on FormatException {
    return const ArtifactClaim(unread: true);
  }
  return json is Map<String, Object?>
      ? ArtifactClaim(
          title: switch (json['title']) {
            final String t when t.trim().isNotEmpty => t.trim(),
            _ => null,
          },
          reads: _texts(json['reads']),
          writes: _texts(json['writes']),
          queries: _texts(json['queries']),
        )
      : const ArtifactClaim(unread: true);
}
