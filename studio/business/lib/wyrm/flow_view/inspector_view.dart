import 'dart:convert';

import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/block_glyph.dart';
import 'package:models/block_type.dart';
import 'package:models/cond_match.dart';
import 'package:models/cond_op.dart';
import 'package:models/field_hint.dart';
import 'package:models/field_id.dart';
import 'package:models/field_label.dart';
import 'package:models/filter_mode.dart';
import 'package:models/flow_block.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_frame.dart';
import 'package:models/hint_editor.dart';
import 'package:models/live_value.dart';
import 'package:models/node_type.dart';
import 'package:models/param_spec.dart';
import 'package:models/plain_value.dart';
import 'package:models/port_role.dart';
import 'package:wyrm_client/wyrm_client.dart' show TypeCode;

import '../decode/block_glyph.dart';
import '../decode/table_value.dart';
import '../flow_each.dart';
import '../mappers/block_cfg.dart';
import '../mappers/config_text.dart';
import '../mappers/flow_blocks.dart';
import '../mappers/flow_fields.dart';
import '../mappers/flow_mapper.dart';
import '../mappers/table_blocks.dart';
import '../mappers/value_text.dart';
import '../rights.dart';
import 'block_view.dart';
import 'each_view.dart';
import 'off.dart';

/// What the inspector says the selected block is.
enum InspectorKind { ports, node, logic, sink, action, my }

/// The note under the inspector's title.
enum InspectorNote {
  /// The inputs block of an inside view.
  inputs,

  /// The outputs block of an inside view.
  outputs,

  /// A point of the tree (`subscribe`, `set`, …).
  treeNode,

  /// An action block with behaviours (ADR 0040 §2).
  actionBlock,

  /// A plain action block.
  action,

  /// Any other: the catalogue's description ([InspectorView.description]).
  catalog,
}

/// Why `Run` of a block's trigger is off ([OffFor.reason]).
enum RunOffReason {
  /// The broker has no `trigger` action.
  noBroker,

  /// The flow is not deployed.
  notDeployed,

  /// The draft differs from the deployed version.
  draft,

  /// A block of a custom block opened from the palette: no instance runs.
  noInstance,

  /// The block's `enabled` is off.
  off,
}

/// How a parameter is typed in the inspector.
enum ParamRowEditor {
  rows,
  suggest,
  choice,
  toggle,
  duration,
  text,

  /// Several columns of a table, in an order ([ParamRowView.selected]).
  columns,
}

/// What the inspector warns of under a parameter.
enum RowWarn {
  /// The table variable a table editor names takes its table from a wire:
  /// the engine refuses to edit it (ADR 0077 §1).
  liveTable,

  /// No table variable of this flow has the id typed.
  noTable,
}

/// How an argument of an action block is typed.
enum ArgRowEditor { choice, toggle, text }

/// One column of a list of maps (`mapping`, `aggregates`).
final class RowsColumn extends Equatable {
  const RowsColumn(
    this.key,
    this.label, {
    this.choices = const IListConst([]),
    this.suggest = false,
    this.required = false,
    this.about = '',
  });

  final String key;

  /// Every item must have it.
  final bool required;

  /// What the key is, in the catalog's words; empty: nothing said.
  final String about;

  /// [choices] are the usual values (the columns of the live table): any
  /// other text may be typed.
  final bool suggest;

  /// [humanize] of [key].
  final String label;
  final IList<String> choices;

  @override
  List<Object?> get props => [key, label, choices, suggest, required, about];
}

/// A list of maps typed a line per item.
final class RowsEditorView extends Equatable {
  const RowsEditorView({required this.columns, required this.rows});

  final IList<RowsColumn> columns;
  final IList<IMap<String, String>> rows;

  @override
  List<Object?> get props => [columns, rows];
}

/// One row of the inspector (spec §6): what every row has, and what its
/// editor needs.
sealed class InspectorRow extends Equatable {
  const InspectorRow({
    required this.id,
    required this.name,
    this.engine = '',
    this.inPort,
    this.hint = '',
    this.group = FieldGroup.none,
    this.pinned,
    this.pinLocked = false,
    this.role,
    this.folded = false,
  });

  /// A port that fires, or an output of events (spec §27).
  final PortRole? role;

  /// Shown inside another row's editor (the condition builder), so the
  /// inspector draws no row of its own for it. It stays in [InspectorView.
  /// rows]: the builder names it by its place there.
  final bool folded;

  final RowId id;

  /// What the row reads ([FlowField.label]).
  final FieldLabel name;

  /// What the engine calls it, when it reads otherwise; else ''.
  final String engine;
  final String? inPort;

  /// The catalogue's description of the field.
  final String hint;
  final FieldGroup group;

  /// On the block or not; null: a row with no pin (`Form`).
  final bool? pinned;

  /// A bound field stays on the block.
  final bool pinLocked;

  List<Object?> get _common => [
    id,
    name,
    engine,
    inPort,
    hint,
    group,
    pinned,
    pinLocked,
    role,
    folded,
  ];
}

/// The form of a block of several (`scale`).
final class FormRowView extends InspectorRow {
  const FormRowView({required this.form, required this.forms})
    : super(id: const FormRow(), name: const FieldLabel.text(''));

  final BlockFormId form;
  final IList<BlockFormId> forms;

  @override
  List<Object?> get props => [..._common, form, forms];
}

/// A field bound by a wire: the value that comes in.
final class BoundRowView extends InspectorRow {
  const BoundRowView({
    required super.id,
    required super.name,
    required this.value,
    required this.source,
    required this.writes,
    super.engine,
    super.inPort,
    super.hint,
    super.group,
    super.pinned,
    super.pinLocked,
    super.role,
    super.folded,
  });

  final String value;

  /// The block the wire comes from (`Go to source`).
  final String source;

  /// The binding writes into a device.
  final bool writes;

  @override
  List<Object?> get props => [..._common, value, source, writes];
}

/// An unbound trigger: `Run`, or why it is off.
final class RunRowView extends InspectorRow {
  const RunRowView({
    required super.id,
    required super.name,
    this.off,
    super.engine,
    super.inPort,
    super.group,
    super.pinned,
    super.pinLocked,
    super.role,
    super.folded,
  });

  final Off<RunOffReason>? off;

  @override
  List<Object?> get props => [..._common, off];
}

/// A command input (`date_range` Next): a button a sample presses; Studio
/// cannot press it.
final class CommandRowView extends InspectorRow {
  const CommandRowView({
    required super.id,
    required super.name,
    super.engine,
    super.inPort,
    super.group,
    super.pinned,
    super.pinLocked,
    super.role,
    super.folded,
  });

  @override
  List<Object?> get props => _common;
}

/// An input of a custom block's inputs block: its default.
final class DefaultRowView extends InspectorRow {
  const DefaultRowView({
    required super.id,
    required super.name,
    required this.value,
    super.group,
    super.pinned,
    super.pinLocked,
  });

  final String value;

  @override
  List<Object?> get props => [..._common, value];
}

/// A parameter of the block's config.
final class ParamRowView extends InspectorRow {
  const ParamRowView({
    required super.id,
    required super.name,
    required this.editor,
    required this.value,
    this.on = false,
    this.choices = const IListConst([]),
    this.rows,
    this.scopeError,
    this.confirm,
    this.selected = const IListConst([]),
    this.warn,
    super.engine,
    super.inPort,
    super.hint,
    super.group,
    super.pinned,
    super.pinLocked,
    super.role,
    super.folded,
  });

  final ParamRowEditor editor;
  final String value;

  /// What a [ParamRowEditor.toggle] shows: the typed value is `true`.
  final bool on;
  final IList<String> choices;
  final RowsEditorView? rows;

  /// A scope the engine would refuse, once it matters.
  final ScopeProblem? scopeError;

  /// `Run on start` asks first, with this warning of the catalogue.
  final String? confirm;

  /// The columns picked, in their order ([ParamRowEditor.columns]).
  final IList<String> selected;

  /// What is wrong with what the parameter names.
  final RowWarn? warn;

  @override
  List<Object?> get props => [
    ..._common,
    editor,
    value,
    on,
    choices,
    rows,
    scopeError,
    confirm,
    selected,
    warn,
  ];
}

/// One operator a condition may pick.
final class OperatorView extends Equatable {
  const OperatorView(this.op, {required this.takes, this.suits = true});

  final CondOperator op;

  /// What it compares with.
  final CondTakes takes;

  /// False: the live table says the column's kind does not suit it. A
  /// condition's own operator is offered all the same, with this said.
  final bool suits;

  @override
  List<Object?> get props => [op, takes, suits];
}

/// One condition of a builder.
final class ConditionView extends Equatable {
  const ConditionView({
    required this.index,
    required this.column,
    required this.op,
    required this.operators,
    this.value = '',
    this.items = const IListConst([]),
    this.low = '',
    this.high = '',
    this.problem,
    this.portRow,
    this.port = '',
    this.portOn = false,
    this.bound = false,
    this.live = '',
  });

  /// The engine's name of its value port (`value.0`).
  final String port;

  /// Its number: `value.<index>` is its port.
  final int index;
  final String column;
  final CondOperator op;

  /// Its constant as each form of field reads it: one value's text
  /// ([CondTakes.value]), the items of a list ([CondTakes.list]), the two
  /// ends of a pair ([CondTakes.pair]).
  final String value;
  final IList<String> items;
  final String low;
  final String high;

  /// What is wrong with the constant; null: nothing.
  final CondProblem? problem;

  /// The operators it may pick: those that suit its column, and its own.
  final IList<OperatorView> operators;

  /// The inspector's row of its port `value.<index>`; null: the catalog
  /// gives it none.
  final int? portRow;

  /// The port is a row of the block.
  final bool portOn;

  /// A wire feeds the port: its value replaces the constant.
  final bool bound;

  /// What comes in along that wire ('' when nothing came yet).
  final String live;

  @override
  List<Object?> get props => [
    index,
    column,
    op,
    value,
    items,
    low,
    high,
    problem,
    operators,
    portRow,
    port,
    portOn,
    bound,
    live,
  ];
}

/// An item of a builder: a condition, or a group of conditions.
sealed class ConditionItemView extends Equatable {
  const ConditionItemView();
}

final class ConditionOneView extends ConditionItemView {
  const ConditionOneView(this.condition);

  final ConditionView condition;

  @override
  List<Object?> get props => [condition];
}

final class ConditionGroupView extends ConditionItemView {
  const ConditionGroupView(this.match, this.conditions);

  final CondMatch match;
  final IList<ConditionView> conditions;

  @override
  List<Object?> get props => [match, conditions];
}

/// A choice the builder writes into another parameter of the block
/// (`match`, `mode`): its value, its choices and the inspector's row it is
/// typed into.
final class CompanionView<T extends Enum> extends Equatable {
  const CompanionView({
    required this.row,
    required this.value,
    required this.choices,
  });

  final int row;
  final T value;
  final IList<T> choices;

  @override
  List<Object?> get props => [row, value, choices];
}

/// A list of conditions: the builder of `table_filter` and of the table
/// editors (ADR 0077 §3, spec §29).
final class ConditionsRowView extends InspectorRow {
  const ConditionsRowView({
    required super.id,
    required super.name,
    required this.items,
    required this.columns,
    required this.operators,
    required this.matchChoices,
    this.match,
    this.mode,
    this.expr,
    this.exprRow,
    this.count,
    this.total,
    super.engine,
    super.hint,
    super.group,
    super.pinned,
    super.pinLocked,
  });

  final IList<ConditionItemView> items;

  /// The columns of the live table; empty: none is known, a column is
  /// typed.
  final IList<String> columns;

  /// Every operator: what a condition with no column yet offers.
  final IList<OperatorView> operators;

  /// How a group's conditions join.
  final IList<CondMatch> matchChoices;

  /// How the list joins; null: the block has no such parameter, or a wire
  /// feeds it.
  final CompanionView<CondMatch>? match;

  /// What the filter does with the rows that pass; null for a block
  /// without it.
  final CompanionView<FilterMode>? mode;

  /// The advanced expression (`expr`): when not empty it picks the rows and
  /// the conditions are not used.
  final String? expr;
  final int? exprRow;

  /// The rows that pass and the rows that came, when the block counts
  /// them and the watch has both.
  final int? count;
  final int? total;

  @override
  List<Object?> get props => [
    ..._common,
    items,
    columns,
    operators,
    matchChoices,
    match,
    mode,
    expr,
    exprRow,
    count,
    total,
  ];
}

/// An argument of an action block.
final class ArgRowView extends InspectorRow {
  const ArgRowView({
    required super.id,
    required super.name,
    required this.editor,
    required this.value,
    this.on = false,
    this.choices = const IListConst([]),
    super.engine,
    super.inPort,
    super.hint,
    super.group,
    super.pinned,
    super.pinLocked,
  });

  final ArgRowEditor editor;
  final String value;

  /// What an [ArgRowEditor.toggle] shows: the typed value is `true`.
  final bool on;
  final IList<String> choices;

  @override
  List<Object?> get props => [..._common, editor, value, on, choices];
}

/// An operand: its typed constant until a binding replaces it.
final class OperandRowView extends InspectorRow {
  const OperandRowView({
    required super.id,
    required super.name,
    required this.value,
    this.range = false,
    super.engine,
    super.inPort,
    super.group,
    super.pinned,
    super.pinLocked,
  });

  final String value;

  /// A range text of `date_range`: a text with the usual ones
  /// ([rangeChoices]).
  final bool range;

  @override
  List<Object?> get props => [..._common, value, range];
}

/// An input an output feeds: its block and what the input reads.
final class RowTarget extends Equatable {
  const RowTarget(this.block, this.field);

  final String block;
  final FieldLabel field;

  @override
  List<Object?> get props => [block, field];
}

/// An output: its value and where it goes.
final class OutputRowView extends InspectorRow {
  const OutputRowView({
    required super.id,
    required super.name,
    required this.value,
    required this.targets,
    this.bad = false,
    super.engine,
    super.group,
    super.pinned,
    super.pinLocked,
    super.role,
    super.folded,
  });

  /// Its value; null: an event that has not fired (or a run not made).
  final String? value;

  /// Every input it feeds; empty: not bound.
  final IList<RowTarget> targets;

  /// The `error` of a block that says why it has no result: its text is
  /// drawn as an error.
  final bool bad;

  @override
  List<Object?> get props => [..._common, value, targets, bad];
}

/// An input with no typed value: its last sample.
final class SampleRowView extends InspectorRow {
  const SampleRowView({
    required super.id,
    required super.name,
    required this.value,
    super.inPort,
    super.group,
    super.pinned,
    super.pinLocked,
    super.role,
    super.folded,
  });

  /// Its sample ('' for none); null: an event that has not fired.
  final String? value;

  @override
  List<Object?> get props => [..._common, value];
}

/// The inspector of the selected block (spec §6).
final class InspectorView extends Equatable {
  const InspectorView({
    required this.id,
    required this.kind,
    required this.glyph,
    required this.note,
    required this.rows,
    this.boundary,
    this.description = '',
    this.openInside = false,
    this.opensRow = false,
    this.each,
  });

  /// The `Each` section of an instance of a custom block (spec §31); null
  /// for any other block.
  final EachSectionView? each;

  /// The block's id: the title, unless it is a [boundary] block.
  final String id;
  final Boundary? boundary;
  final InspectorKind kind;

  /// The block's sign ([blockGlyphOf]).
  final BlockGlyph glyph;
  final InspectorNote note;

  /// The catalogue's description ([InspectorNote.catalog]).
  final String description;

  /// `Open inside` above the rows (an instance on a broker with custom
  /// blocks).
  final bool openInside;

  /// [openInside] opens a `repeat`'s block as its row 0 runs it.
  final bool opensRow;
  final IList<InspectorRow> rows;

  /// The same inspector with [rows].
  InspectorView withRows(IList<InspectorRow> rows) => InspectorView(
    id: id,
    kind: kind,
    glyph: glyph,
    note: note,
    rows: rows,
    boundary: boundary,
    description: description,
    openInside: openInside,
    opensRow: opensRow,
    each: each,
  );

  /// The field of the inspector's row [row] (its index, as the inspector
  /// draws [rows]); null when there is none.
  RowId? rowAt(int row) => row >= 0 && row < rows.length ? rows[row].id : null;

  @override
  List<Object?> get props => [
    id,
    boundary,
    kind,
    glyph,
    note,
    description,
    openInside,
    opensRow,
    rows,
    each,
  ];
}

/// Why `Run` is off for [b], or null when it runs: the engine's `trigger`
/// acts on the deployed flow, so the draft must be it.
Off<RunOffReason>? runOffOf(
  FlowBlock b, {
  required FlowCaps caps,
  required bool isNew,
  required bool deployed,
  required bool differs,
  required String? engineId,
  required Lack? write,
}) {
  if (!caps.trigger) {
    return const OffFor(RunOffReason.noBroker);
  }
  if (isNew || !deployed) {
    return const OffFor(RunOffReason.notDeployed);
  }
  if (differs) {
    return const OffFor(RunOffReason.draft);
  }
  if (engineId == null) {
    return const OffFor(RunOffReason.noInstance);
  }
  if (b.cfgEnabled == false) {
    return const OffFor(RunOffReason.off);
  }
  return offNeeds(write);
}

/// The inspector of block [b] of the canvas draft [d], with [fields] of
/// every block, [live] the values of [b], [runOff] why its trigger does
/// not run, [scopeProblemOf] what is wrong with a scope typed.
InspectorView inspectorViewOf(
  FlowBlock b,
  NodeType? t,
  FlowDraft d,
  Map<String, List<FlowField>> fields,
  LiveValue? Function(String) live, {
  required bool customBlocks,
  required Off<RunOffReason>? runOff,
  required ScopeProblem? Function(String scope) scopeProblemOf,
  bool triggerPorts = false,
  LiveValue? Function(String) Function(FlowBlock)? liveOf,
  EachSectionView? each,
  IMap<String, int> shownCopies = const IMapConst({}),
  OuterLevels outer = const OuterLevels.none(),
}) {
  final edges = d.edges;
  // The table a hint names, read once per name.
  final tables = <String, TableValue?>{};
  TableValue? tableOf(String? of) => of == null
      ? null
      : tables.putIfAbsent(of, () => hintTableOf(b, t, d, of, live, liveOf));
  final builder = hasConditions(t);
  final boundary = Boundary.of(b.id);
  final role = roleOf(b.type);
  final keyed = scopedKeyOf(t);
  FieldLabel inLabelOf(String block, String port) =>
      fields[block]?.where((f) => f.inPort == port).firstOrNull?.label ??
      FieldLabel.text(port);
  final view = InspectorView(
    id: b.id,
    boundary: boundary,
    glyph: blockGlyphOf(b.type, category: t?.knownCategory),
    kind: boundary != null
        ? InspectorKind.ports
        : switch (role) {
            BlockRole.node => InspectorKind.node,
            BlockRole.logic => InspectorKind.logic,
            BlockRole.sink => InspectorKind.sink,
            BlockRole.action => InspectorKind.action,
            BlockRole.custom => InspectorKind.my,
          },
    note: switch (boundary) {
      Boundary.inputs => InspectorNote.inputs,
      Boundary.outputs => InspectorNote.outputs,
      null when role == BlockRole.node => InspectorNote.treeNode,
      null when role == BlockRole.action =>
        behavesOf(t) ? InspectorNote.actionBlock : InspectorNote.action,
      null => InspectorNote.catalog,
    },
    description: t?.description ?? '',
    openInside: customBlocks && opensInside(d, b),
    opensRow: customBlocks && opensRow(d, b),
    each: each,
    rows: [
      if (formOf(b, edges) case final form?)
        FormRowView(
          form: form.id,
          forms: [for (final f in formsOf(b.type)) f.id].lock,
        ),
      for (final f in fields[b.id]!)
        _row(
          b,
          f,
          d,
          live,
          inLabelOf,
          t,
          keyed: keyed,
          shownCopies: shownCopies,
          runOff: runOff,
          scopeProblemOf: scopeProblemOf,
          group: groupOf(t, b, f),
          pinned: fieldPinned(b, f, edges),
          locked: fieldBound(b, f, edges),
          triggerPorts: triggerPorts,
          outer: outer,
          tableOf: tableOf,
          builder: builder,
        ),
    ].lock,
  );
  return builder ? _withConditions(view, b, t, d, live, tableOf) : view;
}

/// The live table the hint `of` of a parameter of [b] names (spec §30):
/// what comes into the input port [of], or — when [of] is the parameter
/// that names a table variable — what that variable holds. Null when none
/// is known, or it is no table.
TableValue? hintTableOf(
  FlowBlock b,
  NodeType? t,
  FlowDraft d,
  String of,
  LiveValue? Function(String) live,
  LiveValue? Function(String) Function(FlowBlock)? liveOf,
) {
  LiveValue? v;
  if (t != null && t.inputs.contains(of)) {
    v = live(portKey(PortSide.input, b.id, of));
  } else if (b.param(of) case JsonText(text: final id)) {
    final variable = d.blocks[id];
    if (variable != null && liveOf != null) {
      v = liveOf(variable)(
        portKey(PortSide.output, variable.id, EnginePort.out.wire),
      );
    }
  }
  return tableValueOf(v?.value, rowsOfMaps: true);
}

/// The levels around the draft on the canvas, the nearest first: the draft
/// each open custom block was entered from. [whole] is false when a level
/// is not known (a block opened from the palette stands in no flow), so a
/// name that is not found may still be one further out.
final class OuterLevels {
  const OuterLevels(this.drafts, {this.whole = true});

  const OuterLevels.none() : drafts = const [], whole = true;

  final List<FlowDraft> drafts;
  final bool whole;
}

/// The levels around the canvas's draft, of the frames it was reached by
/// ([FlowFrame], the outermost first).
OuterLevels outerLevelsOf(Iterable<FlowFrame> frames) {
  final drafts = <FlowDraft>[];
  for (final f in frames.toList().reversed) {
    if (f.instance == null) {
      return OuterLevels(drafts, whole: false);
    }
    drafts.add(f.draft);
  }
  return OuterLevels(drafts);
}

/// A block a parameter names, and the level that has it ([outer]: not the
/// draft on the canvas).
final class NamedBlock {
  const NamedBlock(this.block, this.level, {required this.outer});

  final FlowBlock block;
  final FlowDraft level;
  final bool outer;
}

/// The block the id [id] names from the draft [d]: the nearest one of that
/// id, from [d] outwards through [outer], whatever its type, as the engine
/// resolves a table editor's `table` (`edits::check`, ADR 0077 §1).
NamedBlock? nearestBlock(String id, FlowDraft d, OuterLevels outer) {
  if (d.blocks[id] case final x?) {
    return NamedBlock(x, d, outer: false);
  }
  for (final level in outer.drafts) {
    if (level.blocks[id] case final x?) {
      return NamedBlock(x, level, outer: true);
    }
  }
  return null;
}

/// The ids a `node_ref` parameter [hint] of [b] may name: the blocks of
/// its type on the canvas, then those of the outer levels that no nearer
/// block of the same id hides.
List<String> namedChoices(
  FlowBlock b,
  FieldHint hint,
  FlowDraft d,
  OuterLevels outer,
) {
  final seen = <String>{};
  final out = <String>[];
  for (final level in [d, ...outer.drafts]) {
    final here = [
      for (final x in level.blocks.values)
        if (!(identical(level, d) && x.id == b.id) &&
            !seen.contains(x.id) &&
            (hint.ofType == null || x.type.wire == hint.ofType))
          x.id,
    ]..sort();
    out.addAll(here);
    seen.addAll(level.blocks.keys);
  }
  return out;
}

/// What is wrong with the table variable [id] a `node_ref` parameter
/// [hint] names; null: nothing, or it cannot be known (the name is not on
/// the canvas and the outer levels are not known).
RowWarn? namedWarn(String id, FieldHint hint, FlowDraft d, OuterLevels outer) {
  final found = nearestBlock(id, d, outer);
  if (found == null) {
    return outer.whole ? RowWarn.noTable : null;
  }
  if (hint.ofType != null && found.block.type.wire != hint.ofType) {
    return RowWarn.noTable;
  }
  return isFed(found.level, id) ? RowWarn.liveTable : null;
}

/// The table variable the parameter [p] of [b] names (`editor: node_ref`),
/// when [d] or a level around it has it.
NamedBlock? referencedBlock(
  FlowBlock b,
  ParamSpec p,
  FlowDraft d, [
  OuterLevels outer = const OuterLevels.none(),
]) {
  final hint = p.hint;
  if (hint == null || hint.editor != HintEditor.nodeRef) {
    return null;
  }
  return switch (b.param(p.name)) {
    JsonText(:final text) => switch (nearestBlock(text, d, outer)) {
      final x? when hint.ofType == null || x.block.type.wire == hint.ofType =>
        x,
      _ => null,
    },
    _ => null,
  };
}

/// Whether a wire of [d] feeds the `in` of block [id]: a table variable
/// that takes its table from a wire is live, and no editor changes it.
bool isFed(FlowDraft d, String id) =>
    d.edges.any((e) => e.to == id && e.toPort == EnginePort.in_.wire);

/// [view] with the row of its list of conditions as the builder draws it,
/// and the rows the builder shows inside itself folded.
InspectorView _withConditions(
  InspectorView view,
  FlowBlock b,
  NodeType? t,
  FlowDraft d,
  LiveValue? Function(String) live,
  TableValue? Function(String? of) tableOf,
) {
  final p = t?.params.where(isConditions).firstOrNull;
  if (t == null || p == null) {
    return view;
  }
  final at = view.rows.indexWhere((r) => r.id == FieldId.param(p.name));
  if (at < 0) {
    return view;
  }
  final old = view.rows[at];
  final ops = p.items.where((i) => i.key == condOpKey).firstOrNull;
  final columnHint = p.items
      .where((i) => i.key == condColumnKey)
      .firstOrNull
      ?.hint;
  final table = tableOf(columnHint?.of);
  final kinds = table == null
      ? const <String, ColumnKind>{}
      : columnKindsOf(table);
  OperatorView operator(CondOperator op, {bool suits = true}) =>
      OperatorView(op, takes: condTakesOf(op, ops), suits: suits);
  int? rowOf(RowId id) => switch (view.rows.indexWhere((r) => r.id == id)) {
    final i when i >= 0 => i,
    _ => null,
  };
  final prefix = dynFamiliesOf(
    t,
  ).where((f) => f.index && f.param == p.name).firstOrNull?.prefix;
  ConditionView condition(Cond c) {
    final port = prefix == null ? null : '$prefix${c.index}';
    final id = port == null ? null : FieldId.input(port);
    final row = id == null ? null : rowOf(id);
    final bound =
        port != null && d.edges.any((e) => e.to == b.id && e.toPort == port);
    final suited = ops == null
        ? const <CondOperator>[]
        : operatorsFor(ops, kinds[c.column] ?? ColumnKind.unknown);
    final pair = condPairTexts(c.value);
    return ConditionView(
      index: c.index,
      column: c.column,
      op: c.op,
      value: condValueText(c.value),
      items: condListTexts(c.value).lock,
      low: pair.low,
      high: pair.high,
      // A wire replaces the constant: what is wrong with it does not
      // matter then.
      problem: bound ? null : condProblemOf(c, ops),
      operators: [
        for (final o in suited) operator(o),
        // Its own operator is always there: one the column's kind does
        // not suit, or one this Studio does not know, with that said.
        if (!c.op.isNone && !suited.contains(c.op))
          operator(c.op, suits: false),
      ].lock,
      portRow: row,
      port: port ?? '',
      portOn: row != null && (view.rows[row].pinned ?? false),
      bound: bound,
      live: !bound
          ? ''
          : valueText(
              live(portKey(PortSide.input, b.id, port))?.value ??
                  const PlainValue.nothing(),
            ),
    );
  }

  // A companion parameter of the builder: its row, while it is typed (no
  // wire feeds it), its value and its choices, each read by [of]; a choice
  // this Studio does not know is left out.
  CompanionView<T>? companion<T extends Enum>(
    BlockCfgKey key,
    T Function(JsonValue? v) valueOf,
    T? Function(String wire) of,
  ) {
    final spec = t.params.where((x) => x.key == key).firstOrNull;
    final row = spec == null ? null : rowOf(FieldId.param(spec.name));
    if (spec == null || row == null || view.rows[row] is! ParamRowView) {
      return null;
    }
    return CompanionView<T>(
      row: row,
      value: valueOf(b.paramOr(spec.name, spec.defaultValue)),
      choices: [for (final c in spec.choices) ?of(c)].lock,
    );
  }

  final exprSpec = t.params.where((x) => x.key == BlockCfgKey.expr).firstOrNull;
  int? number(String port) => !t.outputs.contains(port)
      ? null
      : switch (live(portKey(PortSide.output, b.id, port))?.value) {
          PlainValueNumber(:final value) => value.toInt(),
          _ => null,
        };
  final row = ConditionsRowView(
    id: old.id,
    name: old.name,
    engine: old.engine,
    hint: old.hint,
    group: old.group,
    pinned: old.pinned,
    pinLocked: old.pinLocked,
    items: [
      for (final item in condItemsOf(b.param(p.name)))
        switch (item) {
          CondOne(:final cond) => ConditionOneView(condition(cond)),
          CondGroup(:final match, :final conditions) => ConditionGroupView(
            match,
            [for (final c in conditions) condition(c)].lock,
          ),
        },
    ].lock,
    columns: (table?.columns ?? const <String>[]).lock,
    operators: [
      for (final o in ops?.choices ?? const <String>[])
        operator(CondOperator(o)),
    ].lock,
    matchChoices: [
      for (final m
          in p.items.where((i) => i.key == condMatchKey).firstOrNull?.choices ??
              const IListConst<String>([]))
        ?CondMatch.fromWire(m),
    ].lock,
    match: companion(BlockCfgKey.match, condMatchOf, CondMatch.fromWire),
    mode: companion(BlockCfgKey.mode, filterModeOf, FilterMode.fromWire),
    expr: exprSpec == null
        ? null
        : switch (b.param(exprSpec.name)) {
            JsonText(:final text) => text,
            _ => '',
          },
    exprRow: exprSpec == null ? null : rowOf(FieldId.param(exprSpec.name)),
    count: number(countPort),
    total: number(totalPort),
  );
  return view.withRows(view.rows.replace(at, row));
}

InspectorRow _row(
  FlowBlock b,
  FlowField f,
  FlowDraft d,
  LiveValue? Function(String) live,
  FieldLabel Function(String block, String port) inLabelOf,
  NodeType? t, {
  required ScopedKey? keyed,
  required IMap<String, int> shownCopies,
  required Off<RunOffReason>? runOff,
  required ScopeProblem? Function(String scope) scopeProblemOf,
  required FieldGroup group,
  required bool pinned,
  required bool locked,
  required bool triggerPorts,
  required OuterLevels outer,
  required TableValue? Function(String? of) tableOf,
  required bool builder,
}) {
  final behaves = behavesOf(t);
  // The builder shows the value port of each condition, and its own
  // companions while no wire feeds them.
  final folded =
      f.cond != null || (builder && conditionCompanions.contains(f.spec?.key));
  final engine = f.label == FieldLabel.text(f.name) ? '' : f.name;
  final into = f.inPort == null
      ? null
      : wireInto(d, b.id, f.inPort, shownCopies);
  final hint = f.spec?.description ?? '';
  if (into != null) {
    // The value that comes in, not where it comes from (owner decision
    // 2026-11-08): the wire shows the source, `Go to source` selects it.
    return BoundRowView(
      id: f.id,
      name: f.label,
      engine: engine,
      value: fieldValue(b, f, d, live).text,
      source: into.from,
      writes: writesTo(b.type),
      inPort: f.inPort,
      hint: hint,
      group: group,
      pinned: pinned,
      pinLocked: locked,
      role: f.role,
      folded: f.cond != null,
    );
  }
  // An unbound trigger port is a button: the engine's `trigger` action on
  // the deployed flow (spec §19, §27). A broker from before spec 06 0.2.46
  // runs only the `trigger` of a block it runs by hand.
  if (f.kind == FieldKind.input &&
      f.role == PortRole.trigger &&
      (triggerPorts || f.port == EnginePort.trigger && (t?.trigger ?? false))) {
    return RunRowView(
      id: f.id,
      name: f.label,
      engine: engine,
      off: runOff,
      inPort: f.inPort,
      group: group,
      pinned: pinned,
      pinLocked: locked,
      role: f.role,
    );
  }
  // A command (`date_range` Next, `table_page` First) is a button that a
  // sample on its wire presses; Studio has no way to press it itself.
  if (f.command) {
    return CommandRowView(
      id: f.id,
      name: f.label,
      engine: engine,
      inPort: f.inPort,
      group: group,
      pinned: pinned,
      pinLocked: locked,
      role: f.role,
    );
  }
  if (b.id == blockInputsId) {
    // An input of a custom block: its default is typed here.
    return DefaultRowView(
      id: f.id,
      name: f.label,
      value: _text(b.cfgDefaults[f.name] ?? const JsonNull()),
      group: group,
      pinned: pinned,
      pinLocked: locked,
    );
  }
  final p = f.spec;
  if (p != null) {
    final v = b.paramOr(p.name, p.defaultValue);
    final scoped = p.name == keyed?.scope;
    final keyBound =
        keyed != null &&
        d.edges.any((e) => e.to == b.id && e.toPort == keyed.port);
    // A list of maps (`mapping`, `aggregates`): a line per item. A
    // repeat's `columns` and `values`: a line per input of its block,
    // picked among those outside may bind (never a read-only one).
    final bindable = isRepeatBinding(b.type, p.key)
        ? repeatBindableOf(d, b)
        : null;
    // The columns of the live table a hint names (spec §30); none: a
    // column is typed.
    List<String> columnsOf(FieldHint? h) =>
        h != null && h.editor != HintEditor.nodeRef
        ? tableOf(h.of)?.columns ?? const []
        : const [];
    final cells = isCellMap(p);
    final items = bindable != null
        ? repeatBindingColumns(
            p.key!,
            bindable,
            columns: columnsOf(p.valuesHint),
          )
        : cells
        ? [
            ListColumn(
              cellColumnKey,
              choices: columnsOf(p.keysHint),
              suggest: true,
            ),
            const ListColumn(cellValueKey),
          ]
        : isItemRows(p)
        ? [
            for (final i in p.items)
              if (i.choices.isNotEmpty)
                ListColumn(
                  i.key,
                  choices: i.choices.unlock,
                  required: i.required,
                  about: i.description,
                )
              else
                ListColumn(
                  i.key,
                  choices: columnsOf(i.hint),
                  suggest: true,
                  required: i.required,
                  about: i.description,
                ),
          ]
        : listItemsOf(t, p);
    // One column of a table, picked from the live table when one is known.
    final pick = p.hint;
    final columns = columnsOf(pick);
    final several = pick?.editor == HintEditor.columns;
    final named = switch (v) {
      JsonText(:final text) => text,
      _ => '',
    };
    // A block of this flow of the type the hint names (a table variable):
    // one on the canvas, or one of a level around it. The name the block
    // holds stays in the menu when no such variable is found, so it is
    // read beside its warning.
    final List<String>? refs;
    if (pick != null && pick.editor == HintEditor.nodeRef) {
      final found = namedChoices(b, pick, d, outer);
      refs = [
        ...found,
        if (named.isNotEmpty && !found.contains(named)) named,
      ];
    } else {
      refs = null;
    }
    // A time zone or a range text: a text with the usual ones in a menu.
    final suggested = isTimeZoneParam(b.type, p)
        ? timeZoneChoicesOf(b.type)
        : isRangeText(b.type, param: p.key)
        ? rangeChoices
        : p.suggestions.isNotEmpty
        ? p.suggestions.unlock
        : (!several && columns.isNotEmpty ? columns : null);
    return ParamRowView(
      id: f.id,
      name: f.label,
      engine: engine,
      role: f.role,
      folded: folded,
      selected: several ? columnNamesOf(v).lock : const IListConst([]),
      warn: refs == null || pick == null || named.isEmpty
          ? null
          : namedWarn(named, pick, d, outer),
      rows: items == null
          ? null
          : RowsEditorView(
              columns: [
                for (final c in items)
                  RowsColumn(
                    c.key,
                    humanize(c.key),
                    choices: c.choices.lock,
                    suggest: c.suggest,
                    required: c.required,
                    about: c.about,
                  ),
              ].lock,
              rows: [
                for (final r
                    in bindable != null
                        ? repeatBindingRows(v, p.key!)
                        : (cells ? cellRowsOf(v) : listRowsOf(v)))
                  r.lock,
              ].lock,
            ),
      // A scope that the engine would refuse says why, once it matters.
      scopeError: !scoped
          ? null
          : switch (v) {
              JsonText(:final text) when keyBound || text.trim().isNotEmpty =>
                scopeProblemOf(text),
              _ when keyBound => scopeProblemOf(''),
              _ => null,
            },
      // `Run on start` asks first, with the catalog's own warning.
      confirm: p.key == BlockCfgKey.runOnStart && p.warns ? hint : null,
      editor: items != null
          ? ParamRowEditor.rows
          : several
          ? ParamRowEditor.columns
          : suggested != null
          ? ParamRowEditor.suggest
          : p.choices.isNotEmpty || refs != null
          ? ParamRowEditor.choice
          : p.type == TypeCode.bool_
          ? ParamRowEditor.toggle
          // `now`'s clock is a period as a command's (spec 06 0.2.30)
          : (p.key == BlockCfgKey.intervalMs &&
                    (behaves || b.type.known == KnownBlock.now)
                ? ParamRowEditor.duration
                : ParamRowEditor.text),
      on: switch (v) {
        JsonBool(:final value) => value,
        _ => false,
      },
      value: switch (v) {
        JsonMap() || JsonList() => jsonEditText(v),
        JsonNull() => '',
        JsonText(:final text) => text,
        JsonNumber(:final value) => '$value',
        JsonBool(:final value) => '$value',
      },
      choices:
          (refs ?? (several ? columns : null) ?? suggested ?? p.choices.unlock)
              .lock,
      inPort: f.inPort,
      hint: hint,
      group: group,
      pinned: pinned,
      pinLocked: locked,
    );
  }
  if (f.kind == FieldKind.arg) {
    // An argument is typed as its action says: its choices, a toggle,
    // else a value.
    final spec = f.argSpec;
    final a = b.cfgArgs[f.name] ?? const JsonNull();
    return ArgRowView(
      id: f.id,
      name: f.label,
      engine: engine,
      editor: spec != null && spec.choices.isNotEmpty
          ? ArgRowEditor.choice
          : (spec?.type == TypeCode.bool_
                ? ArgRowEditor.toggle
                : ArgRowEditor.text),
      value: _text(a),
      on: switch (a) {
        JsonBool(:final value) => value,
        _ => false,
      },
      choices: spec?.choices ?? const IListConst([]),
      inPort: f.inPort,
      hint: spec?.description ?? '',
      group: group,
      pinned: pinned,
      pinLocked: locked,
    );
  }
  if (f.operand) {
    // An operand holds a typed constant until a binding replaces it; an
    // instance's input its own constant, else the block's default.
    final v = isInstance(b.type)
        ? instanceValueOf(d, b, f.inPort!)
        : operandValueOf(b, f.inPort!);
    return OperandRowView(
      id: f.id,
      name: f.label,
      engine: engine,
      // The range text of a `date_range`: a text with the usual ones.
      range: isRangeText(b.type, port: f.port),
      value: _text(v),
      inPort: f.inPort,
      group: group,
      pinned: pinned,
      pinLocked: locked,
    );
  }
  final shown = fieldValue(b, f, d, live);
  final value = switch (f.port) {
    // An event: when it last fired, and for an error its code and message;
    // a run: its time. Null: none yet.
    _ when group == FieldGroup.events || f.role == PortRole.event => eventText(
      live(portKey(PortSide.output, b.id, f.name)),
    ),
    EnginePort.lastRun when behaves => lastRunText(shown.json),
    _ => shown.text,
  };
  if (f.kind == FieldKind.output) {
    return OutputRowView(
      id: f.id,
      name: f.label,
      engine: engine,
      role: f.role,
      bad:
          f.role == null && f.port == EnginePort.error && shown.text.isNotEmpty,
      value: value,
      targets: [
        if (f.outPort != null)
          for (final e in d.edges)
            if (e.from == b.id && f.sends(e.fromPort))
              RowTarget(e.to, inLabelOf(e.to, e.toPort)),
      ].lock,
      group: group,
      pinned: pinned,
      pinLocked: locked,
    );
  }
  return SampleRowView(
    id: f.id,
    name: f.label,
    role: f.role,
    folded: folded,
    value: value,
    inPort: f.inPort,
    group: group,
    pinned: pinned,
    pinLocked: locked,
  );
}

/// A typed value as its editor's text: a text as itself, anything else as
/// JSON, nothing as ''.
String _text(JsonValue v) => switch (v) {
  JsonNull() => '',
  JsonText(:final text) => text,
  _ => jsonEncode(v.raw),
};
