import 'package:equatable/equatable.dart';
import 'package:models/flow_block.dart';
import 'package:models/plain_value.dart';
import 'package:models/port_side.dart';

import '../../redux/app_state.dart';
import '../decode/flow_rows.dart';
import '../decode/table_value.dart';
import '../flow_each.dart';
import '../flow_run.dart';
import '../mappers/block_cfg.dart';
import '../mappers/flow_blocks.dart';
import 'flow_view.dart';

/// How the instance of the row shown runs, as the watch of the deployed
/// flow tells it (spec 06 0.2.44).
enum RowRunState {
  /// Nothing came yet: no value of the repeat itself (the flow is not
  /// deployed, or the watch's snapshot has not come).
  waiting,

  /// The instance runs: values of its nodes came.
  running,

  /// The repeat's values came but none of this instance: no row has this
  /// number now (it stopped, `gone`, or never started).
  stopped,

  /// The broker shows no live values of this flow, or none of one row (a
  /// broker before 0.2.44 refuses the instance's nodes).
  unseen,
}

/// The bar over the canvas while the block a `repeat` runs is open at a
/// row (flow-editor.md §20): the repeat, the row, its label, how many rows
/// run, how the row's instance runs. An edit inside changes the block for
/// every row.
final class RowBarView extends Equatable {
  const RowBarView({
    required this.repeat,
    required this.block,
    required this.row,
    required this.state,
    this.label,
    this.count,
    this.copy = false,
  });

  /// The frame shows a copy of an instance made once per item (`each`,
  /// spec 06 0.2.47), not a row of a repeat: [repeat] is the instance,
  /// [row] the copy, [label] its item, [count] the length of its list.
  final bool copy;

  /// The repeat's node, as its level names it.
  final String repeat;

  /// The custom block it runs.
  final String block;

  /// The row shown, from 0.
  final int row;
  final RowRunState state;

  /// The row's label (the repeat's `key` column), when it has one.
  final String? label;

  /// How many rows run now (the repeat's `count`); null: not known.
  final int? count;

  /// Rows before it.
  bool get hasPrevious => row > 0;

  /// Rows after it: below [count], or any while it is not known.
  bool get hasNext => switch (count) {
    final n? => row + 1 < n,
    null => true,
  };

  /// Whether row [n] may be shown: from 0, below [count] when known.
  bool allows(int n) => n >= 0 && (count == null || n < (count ?? 0));

  @override
  List<Object?> get props => [repeat, block, row, state, label, count, copy];
}

/// The row bar of [s]; null when no frame is open at a row of a repeat.
RowBarView? rowBarViewOf(AppState s) {
  final fe = s.flowEditor;
  final open = rowFrameOf(fe.frames);
  final row = open?.frame.row;
  final local = open?.frame.instance;
  if (open == null || row == null || local == null) {
    return null;
  }
  final ports = fe.ports;
  final repeat = open.repeat;
  final instance = '$repeat/$row/';
  // A copy of an instance with `each`: the list is in the definition, so
  // its count and the copy's item are known without a live value.
  if (eachOf(open.frame.draft.blocks[local]) case final each?) {
    final n = each.items.length;
    return RowBarView(
      repeat: local,
      block: open.frame.block,
      row: row,
      count: n,
      copy: true,
      label: row < n ? each.items[row] : null,
      state: fe.watchRefused != null
          ? RowRunState.unseen
          : row >= n
          ? RowRunState.stopped
          : ports.keys.any((k) => isKeyUnder(k, instance))
          ? RowRunState.running
          : RowRunState.waiting,
    );
  }
  final count =
      switch (ports[portKey(PortSide.output, repeat, 'count')]?.value) {
        PlainValueNumber(:final value) => value.toInt(),
        _ => null,
      };
  return RowBarView(
    repeat: local,
    block: open.frame.block,
    row: row,
    count: count,
    label: _labelOf(s, open.frame.draft.blocks[local], repeat, row),
    state: fe.watchRefused != null
        ? RowRunState.unseen
        : ports.keys.any((k) => isKeyUnder(k, instance))
        ? RowRunState.running
        : ports.keys.any((k) => sideOfKey(k, repeat) != null)
        ? RowRunState.stopped
        : RowRunState.waiting,
  );
}

/// The label of row [row] of the repeat [b] (engine id [repeat]): what
/// the progress of its block's steps says, else the cell of its `key`
/// column in the repeat's `out` table; null when neither has one.
String? _labelOf(AppState s, FlowBlock? b, String repeat, int row) {
  for (final r in editorRunOf(s)?.steps ?? const <StepRun>[]) {
    if (r.step.repeat.join('/') != repeat) {
      continue;
    }
    for (final i in r.instances) {
      if (i.row == row && i.label != null) {
        return i.label;
      }
    }
  }
  final out = s.flowEditor.ports[portKey(PortSide.output, repeat, 'out')];
  final table = tableValueOf(out?.value);
  final key = b?.cfgText(BlockCfgKey.key) ?? _defaultKey;
  final index = table?.columns.indexOf(_index) ?? -1;
  final at = table?.columns.indexOf(key) ?? -1;
  if (table == null || index < 0 || at < 0) {
    return null;
  }
  for (final cells in table.rows) {
    if (cells.elementAtOrNull(index) case PlainValueNumber(:final value)
        when value == row) {
      return switch (cells.elementAtOrNull(at)) {
        PlainValueText(:final text) when text.isNotEmpty => text,
        PlainValueNumber(:final value) => '$value',
        _ => null,
      };
    }
  }
  return null;
}

/// The repeat's `key` when it names none, and the column of the row
/// numbers in its `out` table (spec 06 0.2.44).
const _defaultKey = 'id';
const _index = 'index';
