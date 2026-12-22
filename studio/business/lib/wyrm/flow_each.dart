import 'dart:convert';

import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/block_type.dart';
import 'package:models/flow_block.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_edge.dart';
import 'package:models/flow_problem.dart';
import 'package:models/flow_problem_kind.dart';
import 'package:models/port_end.dart';

import 'mappers/block_cfg.dart';
import 'mappers/flow_blocks.dart';

// List expansion at deploy (spec 06 0.2.47, ADR 0076 amendment 2026-12-21):
// an instance of a custom block with `each: {items, input?}` is made once
// per item. The engine makes copy `<instance>/<n>` (the item's place in the
// list, from 0); `~def` holds no copies, so everything Studio shows of them
// is worked out here, with the engine's own rules (`wyrm-flow`
// `each.rs`, `each/decode.rs`).

/// Items of one list at most (the engine's `MAX_ITEMS`: its node bound).
const eachMaxItems = 1000;

/// The longest item, in bytes (the engine's `MAX_ITEM_BYTES`).
const eachMaxItemBytes = 128;

/// The segment of a command path that a copy's item fills.
const eachItemMark = '{item}';

/// An instance's `each`, as the definition holds it.
final class EachCfg extends Equatable {
  const EachCfg({this.items = const IListConst([]), this.input});

  /// One copy per item, in this order: copy `n` is `items[n]`.
  final IList<String> items;

  /// The block input that gets the item as its constant in each copy.
  final String? input;

  @override
  List<Object?> get props => [items, input];
}

/// The `each` of block [b]; null when it has none (or is no instance of a
/// custom block: the engine takes the key on an instance only).
///
/// Read as the editor shows it: an item that is no text is shown as its
/// JSON text (the engine refuses it, `expected a text`; typed again here it
/// is a text), an `input` that is no text is none.
EachCfg? eachOf(FlowBlock? b) {
  if (b == null || b.type is! CustomType) {
    return null;
  }
  return switch (b.param(BlockCfgKey.each.wire)) {
    JsonNull() when !b.hasParam(BlockCfgKey.each.wire) => null,
    JsonMap(:final fields) => EachCfg(
      items: switch (fields[_items]) {
        JsonList(:final items) => [
          for (final i in items)
            switch (i) {
              JsonText(:final text) => text,
              final other => jsonEncode(other.raw),
            },
        ].lock,
        _ => const IListConst([]),
      },
      input: switch (fields[_input]) {
        JsonText(:final text) when text.isNotEmpty => text,
        _ => null,
      },
    ),
    _ => const EachCfg(),
  };
}

const _items = 'items';
const _input = 'input';

/// [cfg] of an instance with [each] as its `each` (null: without the key,
/// the instance is made once).
IMap<String, Object?> cfgWithEach(IMap<String, Object?> cfg, EachCfg? each) =>
    each == null
    ? cfg.remove(BlockCfgKey.each.wire)
    : cfg.add(BlockCfgKey.each.wire, <String, Object?>{
        _items: each.items.unlock,
        _input: ?each.input,
      });

/// Why the engine refuses an item (`nodes.<id>.each.items[<i>]: …`), in
/// the order it checks.
enum EachItemProblem {
  /// Longer than [eachMaxItemBytes] bytes.
  long,

  /// No text at all.
  empty,

  /// It starts with `~` (a reserved segment).
  reserved,

  /// A character other than `A-Z a-z 0-9 _ - .`.
  illegal,

  /// The list holds it before.
  twice,
}

final _segment = RegExp(r'^[A-Za-z0-9_.\-]+$');

/// What is wrong with each of [items], by place; null where nothing is. An
/// item is one key segment (`wyrm_core::keyspace::validate_segment`), at
/// most [eachMaxItemBytes] bytes, once in the list (the second one is the
/// one refused).
IList<EachItemProblem?> eachItemProblems(Iterable<String> items) {
  final seen = <String>{};
  return [
    for (final item in items)
      () {
        final own = utf8.encode(item).length > eachMaxItemBytes
            ? EachItemProblem.long
            : item.isEmpty
            ? EachItemProblem.empty
            : item.startsWith('~')
            ? EachItemProblem.reserved
            : !_segment.hasMatch(item)
            ? EachItemProblem.illegal
            : null;
        if (own != null) {
          return own;
        }
        return seen.add(item) ? null : EachItemProblem.twice;
      }(),
  ].lock;
}

/// Why the engine refuses `each.input` (`nodes.<id>.each.input: …`).
enum EachInputProblem {
  /// The block has no input of that name.
  missing,

  /// The input is read-only: only the block's inside feeds it.
  readOnly,

  /// The instance's `values` hold a constant for it too.
  inValues,
}

/// What is wrong with the `input` of [each] on instance [b] of [d]; null
/// when nothing is, or it names none.
EachInputProblem? eachInputProblemOf(FlowDraft d, FlowBlock b, EachCfg each) {
  final input = each.input;
  if (input == null) {
    return null;
  }
  final port = _defOf(d, b)?.inputs.where((p) => p.name == input).firstOrNull;
  if (port == null) {
    return EachInputProblem.missing;
  }
  if (port.readOnly) {
    return EachInputProblem.readOnly;
  }
  return b.cfgValues.containsKey(input) ? EachInputProblem.inValues : null;
}

/// The inputs of instance [b] of [d] that may take the item: every input
/// of its block but a read-only one and one with a constant in `values`.
List<String> eachInputsOf(FlowDraft d, FlowBlock b) {
  final values = b.cfgValues;
  return [
    for (final p in _defOf(d, b)?.inputs ?? const <BlockPort>[])
      if (!p.readOnly && !values.containsKey(p.name)) p.name,
  ];
}

BlockDef? _defOf(FlowDraft d, FlowBlock b) => switch (blockNameOf(b.type)) {
  final name? => d.defs[name],
  null => null,
};

/// Why no instance inside a block may take `each` (`nodes.<id>.each: …`).
enum EachPlaceProblem {
  /// The block is used inside a copy of another list: `{item}` would name
  /// two items.
  nested,

  /// A `repeat` runs the block: its model is compiled once.
  inRepeat,
}

/// Why an instance inside custom block [block] of the flow [root] takes no
/// `each`: a `repeat` of the flow runs [block] (itself or through a block
/// it uses), or an instance with `each` holds it. Null for the flow's own
/// level ([block] null) and for a block used in neither way.
EachPlaceProblem? eachPlaceProblemOf(FlowDraft root, String? block) {
  if (block == null) {
    return null;
  }
  final defs = root.defs.unlock;
  final levels = [root, for (final d in defs.values) d.body];
  final repeated = blockClosure(defs, [
    for (final d in levels)
      for (final b in d.blocks.values)
        if (b.type.known == KnownBlock.repeat) ?runsBlockOf(b),
  ]);
  if (repeated.contains(block)) {
    return EachPlaceProblem.inRepeat;
  }
  final copied = blockClosure(defs, [
    for (final d in levels)
      for (final b in d.blocks.values)
        if (eachOf(b) != null) ?blockNameOf(b.type),
  ]);
  return copied.contains(block) ? EachPlaceProblem.nested : null;
}

/// How many copies instance [b] is made in; null when it has no `each`.
int? copiesOf(FlowBlock? b) => eachOf(b)?.items.length;

/// The copy of instance [b] the canvas shows, given what was picked
/// ([picked], by block id): the one picked while the list has it, else the
/// first. Null when [b] has no `each`, or its list is empty.
int? shownCopyOf(FlowBlock? b, IMap<String, int> picked) {
  final n = copiesOf(b);
  if (b == null || n == null || n == 0) {
    return null;
  }
  final at = picked[b.id] ?? 0;
  return at >= 0 && at < n ? at : 0;
}

/// The copy a wire drawn from an output of [b] reads: for an instance with
/// `each`, the copy shown ([shownCopyOf]; copy 0 while the list is empty,
/// the copy its first item will be); null for any other block.
int? sendingCopyOf(FlowBlock? b, IMap<String, int> picked) =>
    copiesOf(b) == null ? null : (shownCopyOf(b, picked) ?? 0);

/// The wire that input `<to>.<toPort>` shows, of the wires of [d] into it:
/// an input has one wire of each copy of an instance at most, and those of
/// other blocks in a definition written elsewhere. It is the first of the
/// copies shown ([picked], as [shownCopyOf] reads it), else the first. The
/// field's value, its source, and what `Unbind` and a pick at the port take
/// are this wire's. Null when none feeds the input.
FlowEdge? wireInto(
  FlowDraft? d,
  String to,
  String? toPort,
  IMap<String, int> picked,
) {
  FlowEdge? first;
  for (final e in d?.edges ?? const <FlowEdge>[]) {
    if (e.to != to || e.toPort != toPort) {
      continue;
    }
    if (_ofShown(d, e.from, e.fromCopy, picked) &&
        _ofShown(d, e.to, e.toCopy, picked)) {
      return e;
    }
    first ??= e;
  }
  return first;
}

/// [wireInto] of every input of [d] that has a wire, by the input.
Map<PortEnd, FlowEdge> wiresShown(FlowDraft d, IMap<String, int> picked) {
  final out = <PortEnd, FlowEdge>{};
  final settled = <PortEnd>{};
  for (final e in d.edges) {
    final at = e.target;
    if (settled.contains(at)) {
      continue;
    }
    if (_ofShown(d, e.from, e.fromCopy, picked) &&
        _ofShown(d, e.to, e.toCopy, picked)) {
      settled.add(at);
      out[at] = e;
    } else {
      out[at] ??= e;
    }
  }
  return out;
}

bool _ofShown(FlowDraft? d, String id, int? copy, IMap<String, int> picked) =>
    copy == null || copy == shownCopyOf(d?.blocks[id], picked);

/// The wires of [d] that name a copy of instance [id] its list does not
/// have (`<id>/<n>` with `n` past the list): the engine refuses them.
int danglingWiresOf(FlowDraft d, String id) {
  final n = copiesOf(d.blocks[id]) ?? 0;
  return d.edges.where((e) => _dangles(e, id, n)).length;
}

bool _dangles(FlowEdge e, String id, int count) =>
    (e.from == id && (e.fromCopy ?? -1) >= count) ||
    (e.to == id && (e.toCopy ?? -1) >= count);

// ---------- edits of the list ----------

/// One edit of an instance's `each` in the inspector.
sealed class EachEdit extends Equatable {
  const EachEdit();
}

/// The section's switch: on, the instance gets an empty list; off, it
/// loses the key.
final class EachSwitched extends EachEdit {
  const EachSwitched({required this.on});

  final bool on;

  @override
  List<Object?> get props => [on];
}

/// Items typed or pasted into the add field ([text]: several lines, or
/// items between spaces, commas or semicolons — none of which an item may
/// hold): added at the end, in order.
final class EachAdded extends EachEdit {
  const EachAdded(this.text);

  final String text;

  @override
  List<Object?> get props => [text];
}

/// The item at [at] taken out, with the wires of its copy.
final class EachRemoved extends EachEdit {
  const EachRemoved(this.at);

  final int at;

  @override
  List<Object?> get props => [at];
}

/// The item at [from] moved to [to]: the copies are numbered again, and
/// each wire stays with its item.
final class EachMoved extends EachEdit {
  const EachMoved(this.from, this.to);

  final int from;
  final int to;

  @override
  List<Object?> get props => [from, to];
}

/// The item at [at] typed again as [text]: the same copy, another item.
final class EachRetyped extends EachEdit {
  const EachRetyped(this.at, this.text);

  final int at;
  final String text;

  @override
  List<Object?> get props => [at, text];
}

/// The block input that takes the item ([input]; null: none).
final class EachInputPicked extends EachEdit {
  const EachInputPicked(this.input);

  final String? input;

  @override
  List<Object?> get props => [input];
}

/// The wires that name a copy the list does not have, taken out.
final class EachWiresDropped extends EachEdit {
  const EachWiresDropped();

  @override
  List<Object?> get props => const [];
}

/// The items [text] holds: its parts between line ends, spaces, commas and
/// semicolons, the empty ones left out.
List<String> eachItemsIn(String text) => [
  for (final part in text.split(RegExp(r'[\s,;]+')))
    if (part.isNotEmpty) part,
];

/// [d] after [edit] of the `each` of instance [id]; null when the edit
/// changes nothing (or [id] is no instance of a custom block).
///
/// A copy's number is its item's place in the list, so an edit that moves
/// items numbers the wires again: a wire stays with its item. A wire of an
/// item taken out goes with it. Switched on, the wires that read the
/// instance's outputs read copy 0 (the engine refuses a wire from the
/// instance itself); switched off, every copy's wires are the instance's.
FlowDraft? eachEdited(FlowDraft d, String id, EachEdit edit) {
  final b = d.blocks[id];
  if (b == null || b.type is! CustomType) {
    return null;
  }
  final each = eachOf(b);
  FlowDraft put(EachCfg? next, {IList<FlowEdge>? edges}) => d.copyWith(
    blocks: d.blocks.add(id, b.copyWith(cfg: cfgWithEach(b.cfg, next))),
    edges: edges ?? d.edges,
  );
  switch (edit) {
    case EachSwitched(on: true):
      return each != null
          ? null
          : put(
              const EachCfg(),
              edges: [
                for (final e in d.edges)
                  if (e.from == id && e.fromCopy == null)
                    e.copyWith(fromCopy: 0)
                  else
                    e,
              ].lock,
            );
    case EachSwitched(on: false):
      if (each == null) {
        return null;
      }
      // An input takes one wire: of several copies' wires into one input,
      // the first stays; so of the copies' wires from one output into one
      // input, which are one wire now.
      final fed = <String>{};
      final made = <FlowEdge>{};
      return put(
        null,
        edges: [
          for (final e in d.edges)
            if (e.to != id || fed.add(e.toPort))
              if (e.from == id || e.to == id)
                ?_once(
                  made,
                  e.copyWith(
                    fromCopy: e.from == id ? null : e.fromCopy,
                    toCopy: e.to == id ? null : e.toCopy,
                  ),
                )
              else
                e,
        ].lock,
      );
    case EachAdded(:final text):
      final more = eachItemsIn(text);
      return each == null || more.isEmpty
          ? null
          : put(EachCfg(items: each.items.addAll(more), input: each.input));
    case EachRemoved(:final at):
      if (each == null || at < 0 || at >= each.items.length) {
        return null;
      }
      return put(
        EachCfg(items: each.items.removeAt(at), input: each.input),
        edges: _renumbered(
          d.edges,
          id,
          each.items.length,
          (n) => n == at ? null : (n > at ? n - 1 : n),
        ),
      );
    case EachMoved(:final from, :final to):
      final n = each?.items.length ?? 0;
      if (each == null || from == to || from < 0 || to < 0 || from >= n) {
        return null;
      }
      final at = to >= n ? n - 1 : to;
      if (at == from) {
        return null;
      }
      final item = each.items[from];
      return put(
        EachCfg(
          items: each.items.removeAt(from).insert(at, item),
          input: each.input,
        ),
        edges: _renumbered(d.edges, id, n, (k) {
          if (k == from) {
            return at;
          }
          if (from < at && k > from && k <= at) {
            return k - 1;
          }
          if (at < from && k >= at && k < from) {
            return k + 1;
          }
          return k;
        }),
      );
    case EachRetyped(:final at, :final text):
      if (each == null ||
          at < 0 ||
          at >= each.items.length ||
          each.items[at] == text) {
        return null;
      }
      return put(
        EachCfg(items: each.items.replace(at, text), input: each.input),
      );
    case EachInputPicked(:final input):
      return each == null || each.input == input
          ? null
          : put(EachCfg(items: each.items, input: input));
    case EachWiresDropped():
      final n = each?.items.length ?? 0;
      final left = d.edges.removeWhere((e) => _dangles(e, id, n));
      return each == null || left.length == d.edges.length
          ? null
          : d.copyWith(edges: left);
  }
}

/// [e] the first time it is asked for, else null.
FlowEdge? _once(Set<FlowEdge> made, FlowEdge e) => made.add(e) ? e : null;

/// [edges] with the copies of instance [id] numbered again: copy `n` of
/// the [count] there were is copy `to(n)` now; null: its item went, and
/// the wire with it. A wire that named no copy of the list keeps its
/// number.
IList<FlowEdge> _renumbered(
  IList<FlowEdge> edges,
  String id,
  int count,
  int? Function(int) to,
) {
  final out = <FlowEdge>[];
  for (final e in edges) {
    var next = e;
    if (e.from == id) {
      if (e.fromCopy case final n? when n < count) {
        final at = to(n);
        if (at == null) {
          continue;
        }
        next = next.copyWith(fromCopy: at);
      }
    }
    if (e.to == id) {
      if (e.toCopy case final n? when n < count) {
        final at = to(n);
        if (at == null) {
          continue;
        }
        next = next.copyWith(toCopy: at);
      }
    }
    out.add(next);
  }
  return out.lock;
}

/// The config of instance [b] without the `input` of its `each` when that input
/// is not in [keep] (the block no longer has it, or it is read-only now):
/// the engine refuses a deploy that keeps it.
IMap<String, Object?> eachCfgKeeping(FlowBlock b, Set<String> keep) {
  final each = eachOf(b);
  return each == null || each.input == null || keep.contains(each.input)
      ? b.cfg
      : cfgWithEach(b.cfg, EachCfg(items: each.items));
}

// ---------- the engine's words on an `each` ----------

/// What the engine said of the `each` of one instance, by where it said it
/// (`nodes.<id>.each…`, `wyrm-flow` `EachError`).
final class EachRefusals extends Equatable {
  const EachRefusals({
    this.whole = const IListConst([]),
    this.items = const IMapConst({}),
    this.input,
  });

  static const none = EachRefusals();

  /// On the list as a whole, or on the key itself (`.items: 1200 items, at
  /// most 1000`, `: an instance inside a copy takes no each …`).
  final IList<String> whole;

  /// On the item at a place (`.items[3]: …`).
  final IMap<int, String> items;

  /// On `input` (`.input: …`).
  final String? input;

  @override
  List<Object?> get props => [whole, items, input];
}

final _itemAt = RegExp(r'^\.items\[(\d+)\]: (.*)$', dotAll: true);

/// What [problems] (the engine's, of the last check) say of the `each` of
/// the node the engine names [node] (`m`; inside a custom block the
/// instance's path, `a/m`).
EachRefusals eachRefusalsOf(Iterable<FlowProblem> problems, String node) {
  final head = 'nodes.$node.each';
  final whole = <String>[];
  final items = <int, String>{};
  String? input;
  for (final p in problems) {
    final m = p.message;
    if (p.kind != FlowProblemKind.broker || m == null) {
      continue;
    }
    // The answer may put words before the field (`compile: nodes.m…`).
    final at = m.indexOf(head);
    if (at < 0) {
      continue;
    }
    final rest = m.substring(at + head.length);
    if (_itemAt.firstMatch(rest) case final hit?) {
      items[int.parse(hit.group(1)!)] = hit.group(2)!;
    } else if (rest.startsWith('.input: ')) {
      input = rest.substring('.input: '.length);
    } else if (rest.startsWith('.items: ')) {
      whole.add(rest.substring('.items: '.length));
    } else if (rest.startsWith(': ')) {
      whole.add(rest.substring(2));
    } else if (rest.startsWith('.')) {
      whole.add(rest.substring(1));
    }
  }
  return EachRefusals(whole: whole.lock, items: items.lock, input: input);
}
