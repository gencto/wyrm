import 'dart:convert';

import 'package:models/draft_use.dart';
import 'package:models/json_value.dart';
import 'package:models/view_action_kind.dart';

import 'view_doc.dart';

// What a document and a flow definition do with keys, read from their JSON
// (ADR 0058, amendment 2). `drafts/draft_reach.dart` puts it together.

/// What [viewUsesOf] or [flowUsesOf] read; [faults] are the fields whose
/// reach cannot be told, by the part or block that has them.
final class UsesRead {
  const UsesRead(this.uses, this.faults);

  final Set<DraftUse> uses;

  /// Part or block → what is wrong.
  final Map<String, String> faults;
}

/// What the parts of [doc] (its parameters filled in) read, set and run on
/// the page [place]; [roots] are the nodes its parameters stand for.
UsesRead viewUsesOf(ViewDoc doc, String place, Iterable<String> roots) {
  final b = bindingsOf(doc);
  final uses = <DraftUse>{
    for (final k in b.keys) DraftUse(kind: .read, key: k, place: place),
    for (final t in b.templates) ...[
      DraftUse(kind: .read, key: '${t.listKey}/*', place: place),
      for (final r in t.rel)
        DraftUse(kind: .read, key: '${t.listKey}/*/$r', place: place),
    ],
  };
  final faults = <String, String>{};
  for (final a in b.actions) {
    final kind = a.kind;
    if (kind == null || kind == ViewActionKind.open) {
      continue;
    }
    final context = _context(doc, a.part);
    final action = context['action'];
    if (kind == ViewActionKind.invoke && action is! String) {
      faults[a.part] = 'The action it runs is not written out.';
      continue;
    }
    final keys = switch ((a.key, _relative(context['key']))) {
      (final key?, _) => [key],
      (null, final rel?) => [
        for (final t in b.templates)
          if (_within(doc, t.component, a.part))
            if (rel.isEmpty) '${t.listKey}/*' else '${t.listKey}/*/$rel',
        if (rel.isEmpty &&
            !b.templates.any((t) => _within(doc, t.component, a.part)))
          ...roots,
      ],
      _ => const <String>[],
    };
    if (keys.isEmpty) {
      faults[a.part] = 'The key it sets is not written out.';
    }
    for (final key in keys) {
      uses.add(
        kind == ViewActionKind.set
            ? DraftUse(kind: .set, key: key, place: place)
            : DraftUse(
                kind: .act,
                key: key,
                action: action is String ? action : null,
                place: place,
              ),
      );
    }
  }
  for (final u in uses) {
    if (_unfilled.firstMatch(u.key) case final m?) {
      faults['root'] = '`${m[0]}` in `${u.key}` is no parameter of the page.';
    }
  }
  uses.addAll([
    for (final address in _addresses(doc))
      DraftUse(kind: .load, key: address, place: place),
  ]);
  return UsesRead(uses, faults);
}

/// What [doc] loads from outside the tree: the `src` of each `Image`, the
/// one part that reads an address. A `src` that is not plain text stands
/// as it is written: the key whose value it takes, or the function.
Iterable<String> _addresses(ViewDoc doc) sync* {
  for (final c in doc.components.values) {
    if (c.raw case {'component': 'Image', 'src': final Object src}) {
      yield switch (src) {
        String() => src,
        {'path': final String path} when src.length == 1 => path,
        _ => jsonEncode(src),
      };
    }
  }
}

final _unfilled = RegExp(r'\{[^{}/]*\}');

Map<String, Object?> _context(ViewDoc doc, String part) =>
    switch (doc.components[part]?.raw) {
      {'action': {'event': {'context': final Map<String, Object?> c}}} => c,
      _ => const {},
    };

/// The path below a list's child of an action's `key`: `''` for the child
/// itself; null when it is none.
String? _relative(Object? key) => switch (key) {
  {'path': r'$key'} => '',
  {'path': final String p} when p.endsWith(r'/$key') && !p.startsWith('/') =>
    p.substring(0, p.length - r'/$key'.length),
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

/// The fields that name what a block reads, with the scope of a key from a
/// port (`wyrm-flow` `read_fields`).
const _readFields = <String, String>{
  'subscribe': 'key',
  'liveliness': 'key',
  'load_value': 'key',
  'load_history': 'key',
  'get_node': 'key',
  'list_children': 'path',
};

const _blockPrefix = 'block:';
const _item = '{item}';

/// How deep custom blocks are followed, and how many blocks in all (the
/// engine takes 4 and 1000).
const _maxDepth = 8;
const _maxBlocks = 5000;

/// What the flow [def] of the site [root] (`wy/<site>`) reads and commands,
/// its custom blocks and their copies expanded; the place is the block's
/// id.
UsesRead flowUsesOf(JsonMap def, String root) {
  final uses = <DraftUse>{};
  final faults = <String, String>{};
  final json = def.raw;
  final blocks = json['blocks'];
  var count = 0;

  String full(String key) => key.startsWith('wy/')
      ? key
      : '$root/${key.replaceFirst(RegExp('^/+'), '')}';

  void nodes(Object? all, String at, String? item, int depth) {
    if (all is! Map<String, Object?>) {
      return;
    }
    if (depth > _maxDepth) {
      faults[at] = 'Its custom blocks nest too deep.';
      return;
    }
    for (final MapEntry(key: id, value: node) in all.entries) {
      final place = '$at$id';
      if (++count > _maxBlocks) {
        faults[place] = 'The flow has too many blocks.';
        return;
      }
      if (node is! Map<String, Object?>) {
        continue;
      }
      final type = node['type'];
      final field = _readFields[type];
      if (field != null) {
        for (final name in [field, '${field}_scope']) {
          if (node[name] case final String key when key.isNotEmpty) {
            uses.add(DraftUse(kind: .read, key: full(key), place: place));
            if (type == 'list_children') {
              uses.add(
                DraftUse(kind: .read, key: '${full(key)}/*', place: place),
              );
            }
          }
        }
      }
      for (final name in node.keys) {
        if (name.endsWith('_scope') && name != '${field}_scope') {
          faults[place] = 'Studio does not know what its `$name` lets it read.';
        }
      }
      if (type == 'set' || type == 'invoke') {
        final (path, action) = (node['path'], node['action']);
        if (path is! String || (type == 'invoke' && action is! String)) {
          faults[place] = 'What it commands is not written out.';
        } else {
          final key = full(
            path
                .replaceFirst(RegExp(r'/+$'), '')
                .replaceAll(
                  _item,
                  item ?? _item,
                ),
          );
          uses.add(
            DraftUse(
              kind: type == 'set' ? .set : .act,
              key: key,
              action: type == 'invoke' && action is String ? action : null,
              place: place,
            ),
          );
        }
      }
      final inner = switch (type) {
        final String t when t.startsWith(_blockPrefix) => t.substring(
          _blockPrefix.length,
        ),
        'repeat' => switch (node['block']) {
          final String b =>
            b.startsWith(_blockPrefix) ? b.substring(_blockPrefix.length) : b,
          _ => null,
        },
        _ => null,
      };
      if (inner == null) {
        continue;
      }
      final body = blocks is Map<String, Object?> ? blocks[inner] : null;
      if (body is! Map<String, Object?>) {
        faults[place] = 'Its custom block `$inner` is not in the definition.';
        continue;
      }
      final items = switch (node['each']) {
        {'items': final List<Object?> l} => l.whereType<String>().toList(),
        _ => <String?>[item],
      };
      for (final (n, one) in items.indexed) {
        nodes(
          body['nodes'],
          node['each'] == null ? '$place/' : '$place/$n/',
          one,
          depth + 1,
        );
      }
    }
  }

  nodes(json['nodes'], '', null, 0);
  return UsesRead(uses, faults);
}

/// `permissions.maxperm` of [def] as it is written; null: none is.
String? flowMaxpermOf(JsonMap def) => switch (def.raw['permissions']) {
  {'maxperm': final Object level} => '$level',
  _ => null,
};
