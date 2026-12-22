import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'repeat_row.dart';

part 'flow_step.freezed.dart';

/// One progress step of a flow as its definition (`~def`) declares it
/// (ADR 0076): a `step` block, or the step of a block a `repeat` runs once
/// per row (one row of the pipeline for all its instances), and where the
/// pipeline draws it. Found before the first run, so the line exists
/// without one.
@freezed
abstract class FlowStep with _$FlowStep {
  const factory FlowStep({
    /// Its full name, as the progress map keys it: the `id` param behind
    /// the instances of custom blocks it lives in (`j1/copy`); for a
    /// repeated step, the repeat's node and the `id` (`brokers/configure`),
    /// the key of the map's `repeated`.
    required String name,

    /// Its `title` param; its `id` when it has none.
    required String title,

    /// The node of the flow's own level that holds it: the `step` block,
    /// or the instance of the custom block (or the `repeat`) it is inside
    /// of. A pick of the step selects it on the canvas.
    required String block,

    /// The pipeline it reports into (`main` when the block names none).
    @Default('main') String pipeline,

    /// Its `stage` param: steps with one stage name share a column, titled
    /// with it; null: its column comes from the graph.
    String? stage,

    /// Its `total` param: it counts `done` events up to it.
    int? total,

    /// Its column in the pipeline (0 first) and its lane in that column.
    @Default(0) int column,
    @Default(0) int lane,

    /// The step of a repeated block: one instance per row of the repeat.
    @Default(false) bool repeated,

    /// For a repeated step, the `repeat` that runs it, node by node from
    /// the flow's own level (`[brokers]`; `[m1, brokers]` inside the
    /// instance `m1` of a custom block): where a row of it opens. Empty
    /// for any other step.
    @Default(IListConst([])) IList<String> repeat,

    /// The step of an instance made once per item (`each`, spec 06
    /// 0.2.47): one row of the pipeline for all its copies. Each copy's
    /// own step (`<instance>/<n>/<id>`, in the progress map's `steps`),
    /// its number and its item as the label, in the order of the list.
    /// Empty for any other step.
    @Default(IListConst([])) IList<RepeatRow> copies,

    /// For a step of copies, the instance with `each`, node by node from
    /// the flow's own level: where a copy of it opens. Empty for any
    /// other step.
    @Default(IListConst([])) IList<String> each,
  }) = _FlowStep;
}
