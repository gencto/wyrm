import 'dart:convert';

/// The names below `/viewer/` that are the viewer's own, so no project is
/// served there: its data (`api`) and the return of a sign-in (`sso`).
const viewerOwnPaths = {'api', 'sso'};

/// The id of a new project named [title]: lower case letters, digits and
/// `-` (1–64), not one of [taken] (`pump-station`, then `pump-station-2`).
/// Null when the name gives no id.
String? newViewProjectId(String title, Set<String> taken) {
  final words = RegExp('[a-z0-9]+')
      .allMatches(title.toLowerCase())
      .map((m) => m.group(0)!)
      .join('-');
  if (words.isEmpty) {
    return null;
  }
  final base = words.length > 60 ? words.substring(0, 60) : words;
  if (!taken.contains(base) && !viewerOwnPaths.contains(base)) {
    return base;
  }
  for (var n = 2; ; n++) {
    if (!taken.contains('$base-$n')) {
      return '$base-$n';
    }
  }
}

/// The documents of an empty project: its manifest (first) with one page,
/// *Overview*, that shows the project's name.
Map<String, String> emptyViewProject({
  required String id,
  required String title,
}) {
  const doc = 'overview.a2ui.jsonl';
  const version = 'v0.9.1';
  return {
    '$id.project.json': jsonEncode({
      'wyrm_views': 1,
      'id': id,
      'title': title,
      'home': 'overview',
      'pages': [
        {'id': 'overview', 'title': 'Overview', 'doc': doc},
      ],
      'nav': [
        {'page': 'overview'},
      ],
    }),
    doc: [
      jsonEncode({
        'version': version,
        'createSurface': {'surfaceId': id, 'catalogId': 'wyrm:views/0.1'},
      }),
      jsonEncode({
        'version': version,
        'updateComponents': {
          'surfaceId': id,
          'components': [
            {
              'id': 'root',
              'component': 'Column',
              'children': ['title'],
            },
            {
              'id': 'title',
              'component': 'Text',
              'text': title,
              'variant': 'h2',
            },
          ],
        },
      }),
      '',
    ].join('\n'),
  };
}
