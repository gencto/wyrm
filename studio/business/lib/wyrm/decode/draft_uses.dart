import 'dart:convert';

import 'package:models/draft_use.dart';
import 'package:models/draft_use_kind.dart';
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
/// engine takes 4 and 1000), the flows a draft places counted in.
const _maxDepth = 8;
const _maxBlocks = 5000;

/// How deep the flows are followed that a flow places on other sites: the
/// draft's own flow, and so many below it, each placed by the one before.
/// The engine below takes no flow that reaches another site, so a real one
/// nests once.
const maxPlacedFlows = 3;

const _deploy = 'deploy';
final _dataflows = RegExp(r'^wy/[^/]+/dataflows$');

/// What the flow [def] of the site [root] (`wy/<site>`) reads and commands,
/// its custom blocks and their copies expanded; the place is the block's
/// id.
///
/// A block that deploys a flow on a site (`wy/<site>/dataflows`, `deploy`)
/// carries that flow in `args.def` (`wyrm-flow` `commands::places`): what
/// the placed flow reads and commands there is read the same way, rooted
/// at that site, with [DraftUse.placed]. Such a flow is a constant map of
/// the block; one that is not, or comes from a wire, is a fault, for what
/// would run is not what is written.
UsesRead flowUsesOf(JsonMap def, String root) {
  final read = _FlowReach()
    ..flow(def.raw, root, at: '', placed: null, level: 0);
  return UsesRead(read.uses, read.faults);
}

final class _FlowReach {
  final uses = <DraftUse>{};
  final faults = <String, String>{};
  var _count = 0;

  /// The flow [json] of the site [root]: the draft's own ([placed] null,
  /// [at] empty), or the one the block [at] places as [placed].
  void flow(
    Map<Object?, Object?> json,
    String root, {
    required String at,
    required String? placed,
    required int level,
  }) => _Flow(this, json, root, placed, level).nodes(json, at, null, 0);
}

final class _Flow {
  _Flow(this._out, this._json, this._root, this._placed, this._level);

  final _FlowReach _out;
  final Map<Object?, Object?> _json;
  final String _root;
  final String? _placed;
  final int _level;

  String _full(String key) => key.startsWith('wy/')
      ? key
      : '$_root/${key.replaceFirst(RegExp('^/+'), '')}';

  DraftUse _use(
    DraftUseKind kind,
    String key,
    String place, {
    String? action,
  }) => DraftUse(
    kind: kind,
    key: key,
    action: action,
    place: place,
    placed: _placed,
  );

  /// The nodes of [scope] (the flow, or the body of a custom block), whose
  /// ids come after [at].
  void nodes(Map<Object?, Object?> scope, String at, String? item, int depth) {
    final all = scope['nodes'];
    if (all is! Map<String, Object?>) {
      return;
    }
    if (depth > _maxDepth) {
      _out.faults[at] = 'Its custom blocks nest too deep.';
      return;
    }
    final blocks = _json['blocks'];
    for (final MapEntry(key: id, value: node) in all.entries) {
      final place = '$at$id';
      if (++_out._count > _maxBlocks) {
        _out.faults[place] = 'The flow has too many blocks.';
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
            _out.uses.add(_use(.read, _full(key), place));
            if (type == 'list_children') {
              _out.uses.add(_use(.read, '${_full(key)}/*', place));
            }
          }
        }
      }
      for (final name in node.keys) {
        if (name.endsWith('_scope') && name != '${field}_scope') {
          _out.faults[place] =
              'Studio does not know what its `$name` lets it read.';
        }
      }
      if (type == 'set' || type == 'invoke') {
        final (path, action) = (node['path'], node['action']);
        if (path is! String || (type == 'invoke' && action is! String)) {
          _out.faults[place] = 'What it commands is not written out.';
        } else {
          final key = _full(
            path
                .replaceFirst(RegExp(r'/+$'), '')
                .replaceAll(
                  _item,
                  item ?? _item,
                ),
          );
          _out.uses.add(
            _use(
              type == 'set' ? .set : .act,
              key,
              place,
              action: type == 'invoke' && action is String ? action : null,
            ),
          );
          if (type == 'invoke' &&
              action == _deploy &&
              _dataflows.hasMatch(key)) {
            _places(node, scope, id, place, key);
          }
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
        _out.faults[place] =
            'Its custom block `$inner` is not in the definition.';
        continue;
      }
      final items = switch (node['each']) {
        {'items': final List<Object?> l} => l.whereType<String>().toList(),
        _ => <String?>[item],
      };
      for (final (n, one) in items.indexed) {
        nodes(
          body,
          node['each'] == null ? '$place/' : '$place/$n/',
          one,
          depth + 1,
        );
      }
    }
  }

  /// The flow the block [id] of [scope] (at [place]) deploys on the site
  /// of [dataflows].
  void _places(
    Map<String, Object?> node,
    Map<Object?, Object?> scope,
    String id,
    String place,
    String dataflows,
  ) {
    final def = switch (node['args']) {
      {'def': final Map<String, Object?> def} => def,
      _ => null,
    };
    if (def == null) {
      _out.faults[place] =
          'The flow it places is not written out in the block.';
      return;
    }
    if (_fed(scope, '$id.arg.def')) {
      _out.faults[place] =
          'The flow it places comes from a wire, so it is not known.';
      return;
    }
    if (_level >= maxPlacedFlows) {
      _out.faults[place] = 'The flows it places on other sites nest too deep.';
      return;
    }
    final name = switch (def['id']) {
      final String name when name.isNotEmpty => '$dataflows/$name',
      _ => dataflows,
    };
    _out.flow(
      def,
      dataflows.substring(0, dataflows.length - '/dataflows'.length),
      at: '$place/',
      placed: name,
      level: _level + 1,
    );
  }

  /// Whether something of [scope] binds the input [port] (`<node>.<port>`):
  /// an edge into it, or an input of the custom block that [scope] is.
  static bool _fed(Map<Object?, Object?> scope, String port) {
    bool names(Object? to) => switch (to) {
      final String t => t == port,
      final List<Object?> l => l.contains(port),
      _ => false,
    };
    final edges = switch (scope['edges']) {
      final List<Object?> l => l,
      _ => const <Object?>[],
    };
    final inputs = switch (scope['inputs']) {
      final List<Object?> l => l,
      _ => const <Object?>[],
    };
    return edges.any(
          (e) => switch (e) {
            [_, final Object? to, ...] => names(to),
            {'to': final Object? to} => names(to),
            _ => false,
          },
        ) ||
        inputs.any(
          (i) => switch (i) {
            {'to': final Object? to} => names(to),
            _ => false,
          },
        );
  }
}

/// `permissions.maxperm` of [def] as it is written; null: none is.
String? flowMaxpermOf(JsonMap def) => switch (def.raw['permissions']) {
  {'maxperm': final Object level} => '$level',
  _ => null,
};
