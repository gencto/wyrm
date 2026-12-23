import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_project_content.dart';

import '../artifacts/artifact_page.dart';
import '../artifacts/artifact_rules.dart';
import '../decode/artifact_decl.dart';
import '../decode/view_doc.dart';
import '../decode/view_project.dart';

/// The most keys a session for one project takes (ADR 0078).
const viewerCutKeys = 512;

/// The longest key it takes, in bytes.
const viewerCutKeyBytes = 512;

/// What a session for one published project reaches (ADR 0078), read from
/// what its pages bind: a value or the target of an action is its node, a
/// list is its node and what is below, and a page's parameter is the node
/// its values are children of and what is below.
final class ViewerCut {
  const ViewerCut({
    required this.keys,
    required this.commands,
    required this.unserved,
    this.tooWide,
  });

  /// The keys, each a node or `<node>/**`; a key another one covers is not
  /// repeated.
  final IList<String> keys;

  /// A page sets a value or runs an action.
  final bool commands;

  /// The actions the pages run that no such session serves, as
  /// `<key> <action>` ([servedByCut]).
  final IList<String> unserved;

  /// A key a page binds, or a pattern an HTML page declares, that no such
  /// session takes; null: none.
  final String? tooWide;
}

/// The scope of [project]; throws a [FormatException] for a manifest that
/// does not read.
ViewerCut viewerCutOf(
  ViewProjectContent project, {
  required bool artifacts,
}) {
  final nodes = <String>{};
  final below = <String>{};
  final unserved = <String>{};
  var commands = false;
  String? tooWide;
  for (final page in viewProjectOf(
    project.docs[project.manifest] ?? '',
  ).pages) {
    below.addAll(page.params.values);
    // An HTML page declares patterns: a session takes nodes and trees, so
    // each is widened to one; the page's host still holds it to the pattern.
    // One that would be widened past `wy/<site>/<section>/<name>` is taken
    // into no session ([ViewerCut.tooWide]): *Open in browser* says so and
    // hands nothing over.
    void artifact(ViewArtifact a) {
      if (!artifacts) {
        return;
      }
      final writes = artifactMayWrite(a, project.docs[a.file])
          ? a.writes
          : const IListConst<String>([]);
      for (final (all, writing) in [(a.reads, false), (writes, true)]) {
        for (final p in all.take(ArtifactLimits.patterns)) {
          final filled = _filled(p, page.params);
          // As the host reads it: what allows nothing there reaches nothing
          // here, and a pattern of `reads` names no action.
          if (artifactPatternFault(filled, writes: writing) != null) {
            continue;
          }
          // Widened, it would be a section, a site or every site.
          if (artifactCutFault(filled) != null) {
            tooWide ??= p;
            continue;
          }
          final wide = widenedPattern(filled);
          wide.endsWith('/**')
              ? below.add(wide.substring(0, wide.length - '/**'.length))
              : nodes.add(wide);
        }
      }
      commands |= writes.isNotEmpty;
      for (final p in writes) {
        if (_actionPattern.firstMatch(p) case final m?
            when !servedByCut(m[1]!, m[2]!)) {
          unserved.add('${m[1]} ${m[2]}');
        }
      }
      unserved.addAll(a.queries.map((q) => '$q get_table'));
    }

    if (page.artifact case final a?) {
      artifact(a);
      continue;
    }
    final doc = parseViewDoc(project.docs[page.doc] ?? '');
    artifactsOf(doc).values.forEach(artifact);
    final bound = bindingsOf(doc);
    // `{name}` is a page's parameter: its values are under its own node.
    bool literal(String key) => !page.params.keys.any(
      (name) => key.contains('{$name}'),
    );
    nodes.addAll(bound.keys.where(literal));
    below.addAll(bound.templates.map((t) => t.listKey).where(literal));
    for (final use in bound.actions) {
      if (use.kind != .set && use.kind != .invoke) {
        continue;
      }
      commands = true;
      final action = _actionOf(doc, use.part);
      final targets = switch (use.key) {
        final key? => [key],
        // the key is the child of a list, or the page's parameter
        null => [
          for (final t in bound.templates)
            if (_within(doc, t.component, use.part)) '${t.listKey}/*',
          if (bound.templates.every(
            (t) => !_within(doc, t.component, use.part),
          ))
            for (final under in page.params.values) '$under/*',
        ],
      };
      for (final key in targets) {
        final at = _filled(key, page.params);
        if (use.key != null && literal(key)) {
          nodes.add(key);
        }
        if (use.kind == .invoke && action != null && !servedByCut(at, action)) {
          unserved.add('$at $action');
        }
      }
    }
  }
  for (final key in [...nodes, ...below]) {
    if (!_taken(key)) {
      tooWide ??= key;
    }
  }
  bool covered(String key, {required bool self}) => below.any(
    (b) => (self && key == b) || key.startsWith('$b/'),
  );
  return ViewerCut(
    keys: [
      for (final key in below)
        if (!covered(key, self: false)) '$key/**',
      for (final key in nodes)
        if (!covered(key, self: true)) key,
    ].lock,
    commands: commands,
    unserved: unserved.toIList(),
    tooWide: tooWide,
  );
}

/// A pattern of `writes` that names one action.
final _actionPattern = RegExp(r'^(.*)/~act/([^/]+)$');

/// The site's `alarm`, `dql` and `scheduler` links: their ids are reserved,
/// and these actions read or write other keys with the caller's own rights.
const _linkActions = <String, Set<String>>{
  'alarm': {
    'get_alarms',
    'get_alarm',
    'get_notes',
    'acknowledge',
    'ack_all',
    'normal',
    'add_note',
  },
  'dql': {'run', 'add_query', 'edit', 'import', 'get_table'},
  'scheduler': {'add_target', 'edit', 'import'},
};

/// The same of a dataflow.
const _flowActions = {'watch', 'trigger'};

/// The same of the broker's storage: they write beside the node.
const _storageActions = {'rename', 'duplicate'};

/// Whether a session for one project can run [action] at [key]: not an
/// action that acts with its caller's rights on other keys (ADR 0078, *A
/// session for one project*).
bool servedByCut(String key, String action) => switch (key.split('/')) {
  ['wy', _, 'downstream', final link, ...] =>
    !(_linkActions[link]?.contains(action) ?? false),
  ['wy', _, 'dataflows', ...] => !_flowActions.contains(action),
  ['wy', _, 'storage', ...] => !_storageActions.contains(action),
  _ => true,
};

/// Whether the gateway takes [key] in such a session: a node of a section
/// of a site.
bool _taken(String key) {
  final parts = key.split('/');
  return parts.length >= 3 &&
      parts.first == 'wy' &&
      utf8.encode(key).length <= viewerCutKeyBytes - '/**'.length &&
      parts.every(
        (p) =>
            p.isNotEmpty &&
            !p.startsWith('~') &&
            !p.contains('*') &&
            !p.contains(r'$'),
      );
}

String _filled(String key, Map<String, String> params) {
  var out = key;
  for (final e in params.entries) {
    out = out.replaceAll('{${e.key}}', '${e.value}/*');
  }
  return out;
}

/// The action the part [id] of [doc] invokes; null when it names none.
String? _actionOf(ViewDoc doc, String id) => switch (doc.components[id]?.raw) {
  {'action': {'event': {'context': {'action': final String action}}}} => action,
  _ => null,
};

/// Whether [part] is [top] or below it.
bool _within(ViewDoc doc, String top, String part) {
  final seen = <String>{};
  bool walk(String id) {
    if (id == part) {
      return true;
    }
    final c = doc.components[id];
    return c != null && seen.add(id) && childIdsOf(c).any(walk);
  }

  return walk(top);
}
