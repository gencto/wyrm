import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'flow_step.dart';

part 'flow_summary.freezed.dart';

@freezed
abstract class FlowSummary with _$FlowSummary {
  /// One flow of `dataflows/<id>`.
  const factory FlowSummary({
    required String id,
    int? version,
    String? deployedBy,
    @Default(false) bool draft,
    String? problem,
    @Default(IListConst([])) IList<String> reads,
    @Default(IListConst([])) IList<String> writes,
    @Default(0) int blocks,
    String? description,
    @Default(false) bool running,

    /// Its `~val` is not one Studio reads: whether it runs is not known.
    /// It is then neither [draft] nor [running], and is shown as such.
    @Default(false) bool unreadable,

    /// Since when it is in its state (`~val.since`), when the value says.
    DateTime? since,

    /// The progress steps of its newest definition (ADR 0076), in their
    /// columns and lanes; none: it has no steps.
    @Default(IListConst([])) IList<FlowStep> steps,
  }) = _FlowSummary;
}
