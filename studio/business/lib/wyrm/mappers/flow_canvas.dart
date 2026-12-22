import 'dart:math' as math;

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/block_type.dart';
import 'package:models/field_id.dart';
import 'package:models/flow_block.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_edge.dart';
import 'package:models/node_type.dart';
import 'package:models/param_spec.dart';
import 'package:models/port_end.dart';
import 'package:models/undo_tag.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../decode/decoded.dart';
import '../decode/flow_clip.dart';
import '../decode/typed_json.dart';
import 'block_cfg.dart';
import 'config_text.dart';
import 'flow_blocks.dart';
import 'flow_fields.dart';
import 'flow_mapper.dart';

export '../decode/flow_clip.dart' show clipFormat, clipOf;

// What the canvas of the flow editor does to a draft besides wiring
// (studio/docs/design/specs/flow-editor.md §12–§15, owner decisions
// 2026-11-09): pins, the undo history, the clipboard, and the cut of a
// selection into a sub-graph. All pure: the actions of `redux/flow_editor`
// only store what these return.

// ---------- pins (§12) ----------

/// Pins [f] of [b] to the block ([pinned]) or takes it off; null when
/// nothing changes: the field is bound (a bound field always shows), or it
/// already is as asked. An entry equal to the type's default is not kept,
/// so the definition holds only what the user chose.
FlowBlock? withPin(
  FlowBlock b,
  FlowField f,
  Iterable<FlowEdge> edges, {
  required bool pinned,
}) {
  if (fieldBound(b, f, edges) || fieldPinned(b, f, edges) == pinned) {
    return null;
  }
  return b.copyWith(
    pins: pinned == f.onBlock
        ? b.pins.remove(f.id.key)
        : b.pins.add(f.id.key, pinned),
  );
}

/// [d] with every bound field pinned for good: a field that gets a wire
/// (in or out) becomes a row of its block and stays one after the wire is
/// gone (flow-editor.md §12: a wire pins its field). Called by whatever
/// adds a wire.
FlowDraft pinBound(Iterable<NodeType> types, FlowDraft d) {
  if (d.edges.isEmpty) {
    return d;
  }
  final byType = {for (final t in types) t.type: t};
  final touched = {
    for (final e in d.edges) ...[e.from, e.to],
  };
  var blocks = d.blocks;
  for (final id in touched) {
    final b = blocks[id];
    if (b == null) {
      continue;
    }
    var pins = b.pins;
    for (final f in fieldsOf(byType[b.type], b, edges: d.edges)) {
      if (!(pins[f.id.key] ?? f.onBlock) && fieldBound(b, f, d.edges)) {
        pins = pins.add(f.id.key, true);
      }
    }
    if (!identical(pins, b.pins)) {
      blocks = blocks.add(id, b.copyWith(pins: pins));
    }
  }
  return identical(blocks, d.blocks) ? d : d.copyWith(blocks: blocks);
}

// ---------- a new block (§2, §18) ----------

/// A block just added to a draft: the draft with it, and its id.
final class AddedBlock {
  const AddedBlock(this.draft, this.id);

  final FlowDraft draft;
  final String id;
}

/// [d] with a block of [type] at ([x], [y]) with the defaults of its
/// choice parameters (and [cfg] over them) under a fresh id
/// (`<type><n>`; an instance after its block, `mean1`), its pins, and,
/// with [into], a wire from its `out` into that input (a point of the
/// Tree tab dropped on a field) that replaces the one there.
///
/// Other defaults stay out of the definition: the block shows them as the
/// values of its fields, and the engine applies them itself. Writing them
/// would change what a block means (a `scale` with a range parameter maps
/// from the range: it is in its range form).
AddedBlock withNewBlock(
  Iterable<NodeType> types,
  FlowDraft d,
  BlockType type,
  double x,
  double y, {
  Map<String, Object?> cfg = const {},
  Map<FieldId, bool> pins = const {},
  PortEnd? into,
}) {
  final t = types.where((t) => t.type == type).firstOrNull;
  final base = (blockNameOf(type) ?? type.wire).replaceAll(
    RegExp('[^A-Za-z0-9_]'),
    '_',
  );
  var n = 1;
  while (d.blocks.containsKey('$base$n')) {
    n++;
  }
  final id = '$base$n';
  final defaults = <String, Object?>{
    for (final p in t?.params ?? const IListConst<ParamSpec>([]))
      if (p.choices.isNotEmpty && p.defaultValue != null)
        p.name: p.defaultValue?.raw,
  };
  final next = d.copyWith(
    edges: into == null
        ? d.edges
        : d.edges
              .removeWhere((e) => e.target == into)
              .add(FlowEdge.between(PortEnd(id, EnginePort.out.wire), into)),
    blocks: d.blocks.add(
      id,
      FlowBlock(
        id: id,
        type: type,
        cfg: <String, Object?>{...defaults, ...cfg}.lock,
        pins: {for (final e in pins.entries) e.key.key: e.value}.lock,
        x: x,
        y: y,
      ),
    ),
  );
  return AddedBlock(pinBound(types, next), id);
}

// ---------- undo (§13) ----------

/// How many steps back the editor keeps.
const undoLimit = 100;

/// [undo] with [before] (the draft an edit is about to replace) on top, at
/// most [undoLimit] deep. An edit with the same [tag] as the one before it
/// ([lastTag]) is the same step — typing in one field, nudging with the
/// arrows — and adds nothing.
IList<FlowDraft> undoPush(
  IList<FlowDraft> undo,
  FlowDraft before, {
  UndoTag? tag,
  UndoTag? lastTag,
}) {
  if (tag != null && tag == lastTag && undo.isNotEmpty) {
    return undo;
  }
  final next = undo.add(before);
  return next.length > undoLimit ? next.sublist(next.length - undoLimit) : next;
}

/// The draft a step of the history brings back: [step]'s blocks, edges and
/// the rest, under the id and the version [current] has now (a deploy or a
/// new flow's name is no canvas edit and is not undone).
FlowDraft restored(FlowDraft step, FlowDraft current) =>
    step.copyWith(id: current.id, version: current.version);

// ---------- blocks: delete, copy, paste (§13) ----------

/// [d] without the blocks [ids] and every edge to or from them.
FlowDraft withoutBlocks(FlowDraft d, Set<String> ids) => d.copyWith(
  blocks: d.blocks.removeWhere((id, _) => ids.contains(id)),
  edges: d.edges.removeWhere(
    (e) => ids.contains(e.from) || ids.contains(e.to),
  ),
);

/// The blocks [ids] of [d] as clipboard text ([clipFormat]): their
/// config, where they are, their pins, the edges among them, and the
/// definitions of the custom blocks they are instances of. An edge to or
/// from a block outside [ids] is left out, and so are the inputs and
/// outputs blocks of a block's inside. Null when [ids] names no block.
String? clipTextOf(FlowDraft d, Set<String> ids) {
  final part = FlowDraft(
    id: d.id,
    blocks: d.blocks.removeWhere(
      (id, _) => !ids.contains(id) || isBoundary(id),
    ),
    edges: d.edges.removeWhere(
      (e) => !ids.contains(e.from) || !ids.contains(e.to),
    ),
  );
  final defs = blockDefsOf(d);
  return clipTextFor(part, {
    for (final n in blocksUsedBy(part, defs)) n: defs[n]!,
  });
}

/// An id for a pasted block: [id] when it is free, else its name with the
/// next free number (`scale1` → `scale2`, `tank` → `tank1`).
String freeBlockId(String id, bool Function(String) taken) {
  if (!taken(id)) {
    return id;
  }
  final base = id.replaceFirst(RegExp(r'\d+$'), '');
  var n = 1;
  while (taken('$base$n')) {
    n++;
  }
  return '$base$n';
}

/// [d] with the blocks of [clip] added so that the top-left corner of
/// their bounding box is at ([x], [y]) (on the 20 px grid, inside the
/// canvas), and the ids they got. Ids are made unique ([freeBlockId]); the
/// edges among the pasted blocks follow the new ids. The custom blocks the
/// clip carries are copied into [d]'s `blocks`; one whose name [d] already
/// has is not: the flow keeps its own definition.
(FlowDraft, List<String>) pasteClip(
  FlowDraft d,
  FlowDraft clip,
  double x,
  double y,
) {
  if (clip.blocks.isEmpty) {
    return (d, const []);
  }
  final left = clip.blocks.values.map((b) => b.x).reduce(math.min);
  final top = clip.blocks.values.map((b) => b.y).reduce(math.min);
  double snap(double v) => math.max(0, (v / 20).round() * 20.0);
  final ids = <String, String>{};
  var blocks = d.blocks;
  for (final b in clip.blocks.values) {
    final id = freeBlockId(b.id, blocks.containsKey);
    ids[b.id] = id;
    blocks = blocks.add(
      id,
      b.copyWith(id: id, x: snap(x + b.x - left), y: snap(y + b.y - top)),
    );
  }
  final defs = blockDefsOf(d);
  final brought = clipBlocksOf(clip);
  final next = d.copyWith(
    blocks: blocks,
    edges: d.edges.addAll([
      for (final e in clip.edges)
        if (ids[e.from] != null && ids[e.to] != null)
          e.copyWith(from: ids[e.from]!, to: ids[e.to]!),
    ]),
  );
  return (
    brought.keys.every(defs.containsKey)
        ? next
        : withBlockDefs(next, {...brought, ...defs}),
    ids.values.toList(),
  );
}

// ---------- a selection as a sub-graph (§13, for custom blocks) ----------

/// One port of the block a selection would become.
final class SubflowPort {
  const SubflowPort({
    required this.name,
    required this.inside,
    required this.outside,
  });

  /// Its name on the new block: unique among the block's inputs or outputs.
  final String name;

  /// The ends inside the selection. An input: every inside input the
  /// outside source feeds. An output: the one inside output it sends.
  final List<PortEnd> inside;

  /// The ends outside the selection. An input: the one outside output that
  /// feeds it. An output: every outside input it feeds.
  final List<PortEnd> outside;

  @override
  String toString() => 'SubflowPort($name $inside ⇄ $outside)';
}

/// A selection cut out of a draft: what a custom block would hold, and the
/// ports it would have.
final class Subflow {
  const Subflow({
    required this.blocks,
    required this.edges,
    required this.inputs,
    required this.outputs,
  });

  /// The selected blocks.
  final IMap<String, FlowBlock> blocks;

  /// The edges with both ends inside.
  final IList<FlowEdge> edges;

  /// One per outside output that feeds the selection.
  final List<SubflowPort> inputs;

  /// One per inside output that feeds a block outside.
  final List<SubflowPort> outputs;
}

/// The blocks [ids] of [d] as a sub-graph. An edge with both ends inside
/// stays inside. An edge that crosses the boundary becomes a port of the
/// new block: from outside in, an input (one per outside source, so a
/// source that feeds two inside inputs is one input); from inside out, an
/// output (one per inside source). Ports are in the order of [d]'s edges
/// and named after the inside end: the node for `in`/`out`, else the port
/// (`in.` dropped), with the node in front when two would read alike.
///
/// The port of one copy of an instance made once per item (`each`) is an
/// end of its own, named as a definition names it (`<instance>/<n>`,
/// [FlowEdge.writtenSource]): two copies that feed the selection are two
/// inputs, and a wire keeps its copy across the boundary.
Subflow extractSubflow(FlowDraft d, Set<String> ids) {
  final blocks = d.blocks.removeWhere((id, _) => !ids.contains(id));
  bool inside(String id) => blocks.containsKey(id);
  final ins = <PortEnd, List<PortEnd>>{};
  final outs = <PortEnd, List<PortEnd>>{};
  final inner = <FlowEdge>[];
  for (final e in d.edges) {
    final a = inside(e.from);
    final b = inside(e.to);
    if (a && b) {
      inner.add(e);
    } else if (b) {
      ins.putIfAbsent(e.writtenSource, () => []).add(e.writtenTarget);
    } else if (a) {
      outs.putIfAbsent(e.writtenSource, () => []).add(e.writtenTarget);
    }
  }
  String clean(String s) => s.replaceAll(RegExp('[^A-Za-z0-9_]'), '_');
  List<String> names(Iterable<PortEnd> ends) {
    String short(PortEnd end) {
      final port = end.param ?? end.port;
      final main = switch (end.known) {
        EnginePort.in_ || EnginePort.out => true,
        _ => false,
      };
      return clean(main ? end.block : port);
    }

    final ends0 = ends.toList();
    final plain = [for (final e in ends0) short(e)];
    final used = <String>{};
    return [
      for (final (i, e) in ends0.indexed)
        () {
          var n = plain.where((p) => p == plain[i]).length > 1
              ? clean('${e.block}_${plain[i]}')
              : plain[i];
          final base = n;
          for (var k = 2; !used.add(n); k++) {
            n = '$base$k';
          }
          return n;
        }(),
    ];
  }

  final inNames = names(ins.values.map((t) => t.first));
  final outNames = names(outs.keys);
  return Subflow(
    blocks: blocks,
    edges: inner.lock,
    inputs: [
      for (final (i, e) in ins.entries.indexed)
        SubflowPort(name: inNames[i], inside: e.value, outside: [e.key]),
    ],
    outputs: [
      for (final (i, e) in outs.entries.indexed)
        SubflowPort(name: outNames[i], inside: [e.key], outside: e.value),
    ],
  );
}

// ---------- typing a field's value (§15: the inspector, the viewer) ----------

/// How a field's value is typed.
enum FieldEdit {
  /// One of the parameter's choices.
  choice,

  /// A bool.
  toggle,

  /// A number.
  number,

  /// A map or a list, as JSON: the text must parse.
  json,

  /// A text, kept as it is.
  text,

  /// A value read as JSON when the text parses (`2` is a number, `AHU-` a
  /// text): an operand's constant, an `invoke` argument, a `dynamic`
  /// parameter.
  any,
}

/// Why a field's value cannot be typed.
enum FieldLocked {
  /// A wire feeds it: the binding wins over a typed value.
  bound,

  /// An output: the block computes it.
  output,

  /// An input that holds no typed value: it takes a wire.
  input,
}

/// Why a typed text is refused.
enum FieldEditError { number, json, toggle }

/// How the value of [f] of [b] is typed, or why it is not. The inspector's
/// row and the value viewer's edit mode read the same answer.
({FieldEdit? edit, FieldLocked? locked}) fieldEditOf(
  FlowBlock b,
  FlowField f,
  Iterable<FlowEdge> edges,
) {
  if (f.inPort != null &&
      edges.any((e) => e.to == b.id && e.toPort == f.inPort)) {
    return (edit: null, locked: FieldLocked.bound);
  }
  if (f.spec case final p?) {
    return (
      edit: p.choices.isNotEmpty
          ? FieldEdit.choice
          : switch (p.type) {
              TypeCode.bool_ => FieldEdit.toggle,
              TypeCode.number => FieldEdit.number,
              TypeCode.map || TypeCode.array => FieldEdit.json,
              TypeCode.dynamic_ => FieldEdit.any,
              TypeCode.string ||
              TypeCode.enum_ ||
              TypeCode.null_ ||
              TypeCode.binary => FieldEdit.text,
            },
      locked: null,
    );
  }
  // An action's argument is typed as the action says (its choices, a
  // bool, a number); with no word of the action, as any value.
  if (f.argSpec case final p?) {
    return (
      edit: p.choices.isNotEmpty
          ? FieldEdit.choice
          : switch (p.type) {
              TypeCode.bool_ => FieldEdit.toggle,
              TypeCode.number => FieldEdit.number,
              TypeCode.map || TypeCode.array => FieldEdit.json,
              TypeCode.string || TypeCode.enum_ => FieldEdit.text,
              TypeCode.null_ ||
              TypeCode.binary ||
              TypeCode.dynamic_ => FieldEdit.any,
            },
      locked: null,
    );
  }
  // A range text (`date_range` `in`) stays a text: `2026` is a year to
  // the engine, not the number JSON would make of it.
  if (f.operand &&
      (isRangeText(b.type, port: f.port) || isTextOperand(b.type, f.port))) {
    return (edit: FieldEdit.text, locked: null);
  }
  if (f.kind == FieldKind.arg || f.operand) {
    return (edit: FieldEdit.any, locked: null);
  }
  return (
    edit: null,
    locked: f.kind == FieldKind.output ? FieldLocked.output : FieldLocked.input,
  );
}

/// The typed value of [f] of [b] as the config holds it: the config's
/// value, else the parameter's default; [JsonNull] when it has none.
JsonValue fieldEditValue(FlowBlock b, FlowField f) => switch (f) {
  FlowField(:final spec?) => b.paramOr(spec.name, spec.defaultValue),
  FlowField(kind: FieldKind.arg) => b.cfgArgs[f.name] ?? const JsonNull(),
  FlowField(operand: true, :final inPort?) => operandValueOf(b, inPort),
  _ => const JsonNull(),
};

/// The typed value of [f] of [b] as the text its editor starts with: the
/// config's value, else the parameter's default; a map or a list as
/// indented JSON; a text as itself.
String fieldEditText(FlowBlock b, FlowField f) =>
    jsonEditText(fieldEditValue(b, f));

/// What is wrong with [text] as a value typed by [edit]; null when it can
/// be saved. Empty text is always right: it removes the value.
FieldEditError? fieldEditError(String text, FieldEdit edit) {
  final s = text.trim();
  if (s.isEmpty) {
    return null;
  }
  switch (edit) {
    case FieldEdit.number:
      final n = num.tryParse(s);
      return n == null || !n.isFinite ? FieldEditError.number : null;
    case FieldEdit.json:
      // decoded at the boundary: no JSON, or nested past the bound, is
      // an error to show, never a throw in the build
      return switch (typedJsonOf(s).orNull) {
        JsonMap() || JsonList() => null,
        _ => FieldEditError.json,
      };
    case FieldEdit.toggle:
      return bool.tryParse(s) == null ? FieldEditError.toggle : null;
    case FieldEdit.choice || FieldEdit.text || FieldEdit.any:
      return null;
  }
}

/// [text] as the value an editor of kind [edit] writes into the config: a
/// number, a bool, a decoded structure; else the text itself. A text that
/// does not read as its kind stays a text (the engine's validation says
/// what is wrong with it).
JsonValue typedText(String text, FieldEdit edit) {
  final s = text.trim();
  switch (edit) {
    case FieldEdit.number:
      return switch (num.tryParse(s)) {
        final n? => JsonNumber(n),
        null => JsonText(text),
      };
    case FieldEdit.toggle:
      return switch (bool.tryParse(s)) {
        final b? => JsonBool(b),
        null => JsonText(text),
      };
    // A text that does not decode (no JSON, or nested past the bound,
    // `typedJsonOf`) stays the text: no such value reaches a config.
    // JSON `null` decodes to null (it removes the value), not to the text.
    case FieldEdit.json:
      return switch (typedJsonOf(text)) {
        Valid(:final value) => value,
        Invalid() => JsonText(text),
      };
    case FieldEdit.any:
      if (s.isEmpty) {
        return JsonText(text);
      }
      return switch (typedJsonOf(s)) {
        Valid(:final value) => value,
        Invalid() => JsonText(text),
      };
    case FieldEdit.choice || FieldEdit.text:
      return JsonText(text);
  }
}
