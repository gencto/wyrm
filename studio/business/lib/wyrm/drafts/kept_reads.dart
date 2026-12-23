import '../decode/view_doc.dart';
import '../keys.dart';
import '../views/view_project.dart';
import 'apply_draft.dart';
import 'draft_reach.dart';

/// What the pages a person has read: the keys and the lists that a picture
/// of a proposed page may show (ADR 0079). The author of a draft picks the
/// keys in it, so whoever may see the person's pages would else see every
/// value the person may read.
///
/// Counted are Studio's parts of the kept project, with every parameter at
/// any node it may stand for. What an HTML file declares is not: no picture
/// shows it.
final class KeptReads {
  const KeptReads._(this._keys, this._lists);

  /// Of the project [now]; null: it is new, and nothing is kept.
  factory KeptReads.of(DraftProject? now) {
    final keys = <String>{};
    final lists = <String>{};
    final pages = now == null ? null : viewProjectIn(now)?.pages;
    for (final page in pages ?? const <ViewPageDef>[]) {
      if (page.artifact != null) {
        continue;
      }
      final b = bindingsOf(filledDocOf(now!, page));
      keys.addAll(b.keys);
      for (final t in b.templates) {
        lists.add(t.listKey);
        keys.addAll([for (final rel in t.rel) '${t.listKey}/*/$rel']);
      }
    }
    return KeptReads._(keys, lists);
  }

  /// Patterns of keys, and of the nodes whose children are listed.
  final Set<String> _keys;
  final Set<String> _lists;

  /// A segment no key has: a path below it is one below any child.
  static const _anyChild = '{}';

  /// The key [key] and no other: a pattern, a selector and what the broker
  /// keeps beside a node are none of the project's keys.
  static bool _plain(String key) => key
      .split('/')
      .every((s) => s.isNotEmpty && !s.contains(RegExp(r'[*$?#~]')));

  static bool _any(Set<String> patterns, String key) =>
      _plain(key) && patterns.any((p) => keyMatches(p, key));

  /// What a picture of a page that reads [b] shows of it.
  PictureReads shown(ViewBindings b) {
    final keys = b.keys.where((k) => _any(_keys, k)).toSet();
    final templates = <ViewTemplate>[];
    final examples = <String, Object?>{};
    final withheld = <String>{};
    for (final t in b.templates) {
      if (!_any(_lists, t.listKey)) {
        // its rows are the names of nodes: one stands for them
        examples['${t.path}/$exampleRow/\$name'] = exampleRow;
        withheld.add(t.holder);
        continue;
      }
      templates.add(
        ViewTemplate(
          holder: t.holder,
          listKey: t.listKey,
          component: t.component,
          rel: {
            for (final rel in t.rel)
              if (_any(_keys, '${t.listKey}/$_anyChild/$rel')) rel,
          },
          targets: const {},
        ),
      );
    }
    final rows = {for (final t in templates) t.listKey: t.rel};
    for (final MapEntry(key: part, value: paths) in b.paths.entries) {
      final all = paths.every(
        (p) => switch (p.under) {
          null => keys.contains(p.path),
          final list => rows[list]?.contains(p.path) ?? false,
        },
      );
      if (!all) {
        withheld.add(part);
      }
    }
    return PictureReads(
      bindings: ViewBindings(keys: keys, templates: templates),
      examples: examples,
      withheld: withheld,
    );
  }

  /// The name of the one row a list that is not read is drawn with.
  static const exampleRow = '…';
}

/// What a picture reads, and what it draws in place of the rest.
final class PictureReads {
  const PictureReads({
    required this.bindings,
    this.examples = const {},
    this.withheld = const {},
  });

  final ViewBindings bindings;

  /// Data for the rows of the lists that are not read: path → value.
  final Map<String, Object?> examples;

  /// The parts with something that is not read, by id: they are marked.
  final Set<String> withheld;
}
