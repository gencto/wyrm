import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../indicators/quality_mark.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';

/// Where one step of a flow stands (ADR 0076): not reached yet in this
/// run, running, done, failed, or cancelled (by the flow's own logic); or
/// not known (no progress read: offline.md §2). Each state is a word, a
/// colour and a mark of its own shape, so it reads without colour (board
/// *Design system* §05).
enum FlowStepStateVm {
  pending(Tone.neutral, Mark.ring),
  running(Tone.ember, Mark.none),
  done(Tone.good, Mark.check),
  failed(Tone.bad, Mark.cross),
  cancelled(Tone.neutral, Mark.slashed),
  unknown(Tone.neutral, Mark.dashed);

  const FlowStepStateVm(this.tone, this.mark);

  final Tone tone;

  /// Its mark; [running] has none: a spinner stands there.
  final Mark mark;

  String get label => switch (this) {
    pending => S.current.flowStepPending,
    running => S.current.flowStepRunning,
    done => S.current.flowStepDone,
    failed => S.current.flowStepFailed,
    cancelled => S.current.flowStepCancelled,
    unknown => S.current.stateUnknown,
  };

  /// The colour of its mark, its segment and the line of its pill.
  Color ink(AppColors c) => switch (this) {
    pending || unknown => c.muted,
    running => c.ember,
    done => c.good,
    failed => c.bad,
    cancelled => c.text4,
  };

  /// The fill of its pill and of its block's header.
  Color tint(AppColors c) => switch (this) {
    pending || unknown => c.ground2,
    cancelled => c.ground3,
    running || done || failed => toneTint(c, tone),
  };

  /// The border of its pill and of its block.
  Color line(AppColors c) => switch (this) {
    pending || cancelled || unknown => c.line2,
    running || done || failed => toneLine(c, tone),
  };

  /// Its title: dim while it waits or after it was cancelled.
  Color text(AppColors c) => switch (this) {
    pending || cancelled || unknown => c.text3,
    running || done || failed => c.text1,
  };
}

/// Where a run of a pipeline stands: never started, or as a step does.
/// A run is never cancelled (ADR 0076: a flow cannot stop work it sent);
/// it ends when no step runs and every step is done, or one failed. Its
/// state is not taken from a value held from before ([stale]: the steps
/// show what was last sent) nor made up without one ([unknown])
/// (offline.md §2).
enum FlowRunStateVm {
  idle,
  running,
  done,
  failed,
  stale,
  unknown;

  /// The step state it is drawn as (its word, colour and mark).
  FlowStepStateVm get look => switch (this) {
    idle => FlowStepStateVm.pending,
    running => FlowStepStateVm.running,
    done => FlowStepStateVm.done,
    failed => FlowStepStateVm.failed,
    stale || unknown => FlowStepStateVm.unknown,
  };

  String get label => switch (this) {
    idle => S.current.flowRunIdle,
    stale => S.current.stale,
    running || done || failed || unknown => look.label,
  };
}

/// Row [row] of the repeated step [step] picked in the pipeline: the
/// repeat's block opens as that row runs it (flow-editor.md §20).
final class StepRowRef extends Equatable {
  const StepRowRef(this.step, this.row);

  /// The id of the step.
  final String step;

  /// The instance's row number, from 0.
  final int row;

  @override
  List<Object?> get props => [step, row];
}

/// One instance of a repeat step (a CI matrix row): the row number of the
/// data it runs for (its step `<repeat>/<row>/<id>`) and the label of that
/// row (`edge-01`), when the repeat has a label column.
final class FlowStepInstanceVm extends Equatable {
  const FlowStepInstanceVm({
    required this.row,
    required this.state,
    this.label,
    this.duration,
    this.message,
    this.copy = false,
  });

  /// A copy of an instance with a list (`each`), not a row of a `repeat`:
  /// [row] is the copy's number and [label] its item.
  final bool copy;

  /// From 0.
  final int row;
  final String? label;
  final FlowStepStateVm state;

  /// How long it took, or runs so far; null: it has not started.
  final Duration? duration;

  /// The engine's or the block's words with its last event.
  final String? message;

  /// What it is called: its row, and its label when it has one.
  String get name => switch (label) {
    final l? when copy => S.current.flowCopyLabelled(row, l),
    null when copy => S.current.flowCopy(row),
    final l? => S.current.flowRowLabelled(row, l),
    null => S.current.flowRow(row),
  };

  @override
  List<Object?> get props => [row, label, state, duration, message, copy];
}

/// One step of a flow (a `step` block, or a step of a repeated block),
/// where Studio draws it: its [stage] (a column: the place of its stage
/// name, else its depth from the `run` block) and its [lane] in that
/// column (parallel steps).
final class FlowStepVm extends Equatable {
  const FlowStepVm({
    required this.id,
    required this.title,
    required this.state,
    this.stage = 0,
    this.lane = 0,
    this.stageName,
    this.duration,
    this.message,
    this.instances = const [],
    this.count,
    this.total,
  });

  /// The step's id within the flow: a readable name made from its title
  /// (`back_up_config`, `brokers/edge-01/configure`).
  final String id;

  /// Its `title` param, as typed.
  final String title;
  final FlowStepStateVm state;
  final int stage;
  final int lane;

  /// Its `stage` param: the title of its column; null: the column comes
  /// from the graph and has no title.
  final String? stageName;

  /// How long it took, or runs so far; null: it has not started.
  final Duration? duration;

  /// The words of its last event (`message` input), shown on hover; a
  /// failed step shows them in its pill.
  final String? message;

  /// A repeat step: one per row, in row order, each with its own state;
  /// empty: a plain step.
  final List<FlowStepInstanceVm> instances;

  /// A step that counts `done` events up to its `total` (a loop in one
  /// block): `3 of 10`; null: it does not count.
  final int? count;
  final int? total;

  bool get repeats => instances.isNotEmpty;

  /// How many instances (or counted events) are done, and of how many.
  int get doneOf => repeats
      ? instances.where((i) => i.state == FlowStepStateVm.done).length
      : count ?? 0;
  int get outOf => repeats ? instances.length : total ?? 0;

  /// Its counts can be told: a repeat whose state is not known does not
  /// know how many of its instances are done either.
  bool get counted => !(repeats && state == FlowStepStateVm.unknown);

  /// How many instances failed.
  int get failedOf =>
      instances.where((i) => i.state == FlowStepStateVm.failed).length;

  /// Its pill needs a second line: the counts of a repeat or counting
  /// step, the message of a failed one.
  bool get tall =>
      repeats ||
      total != null ||
      (state == FlowStepStateVm.failed && (message ?? '').isNotEmpty);

  /// What a hover shows: the whole title, the state and the time, the
  /// message.
  String get hint => [
    title,
    [state.label, if (duration case final d?) Formats.stepTime(d)].join(' · '),
    if (outOf > 0 && counted) S.current.flowStepCount(doneOf, outOf),
    if (failedOf > 0 && counted) S.current.flowStepFailedCount(failedOf),
    ?message,
  ].join('\n');

  @override
  List<Object?> get props => [
    id,
    title,
    state,
    stage,
    lane,
    stageName,
    duration,
    message,
    instances,
    count,
    total,
  ];
}

/// The last run of one pipeline of a flow (`progress/<pipeline>`): its
/// number, state and time, and every step of the flow, in the order of
/// their stages and lanes. A flow that has steps and never ran has
/// [number] null and every step pending.
final class FlowRunVm extends Equatable {
  const FlowRunVm({
    required this.steps,
    this.pipeline = 'main',
    this.number,
    this.state = FlowRunStateVm.idle,
    this.elapsed,
  });

  final String pipeline;

  /// The run's number; null: it never ran.
  final int? number;
  final FlowRunStateVm state;

  /// From its start to its end, or to now while it runs.
  final Duration? elapsed;
  final List<FlowStepVm> steps;

  /// The steps by stage: one list per column, each sorted by lane.
  List<List<FlowStepVm>> get stages {
    final byStage = <int, List<FlowStepVm>>{};
    for (final s in steps) {
      (byStage[s.stage] ??= []).add(s);
    }
    final keys = byStage.keys.toList()..sort();
    return [
      for (final k in keys) byStage[k]!..sort((a, b) => a.lane - b.lane),
    ];
  }

  /// The title of each column: the stage name of its steps; null where
  /// they have none.
  List<String?> get stageTitles => [
    for (final col in stages) col.map((s) => s.stageName).nonNulls.firstOrNull,
  ];

  /// The steps in the order the bar draws them: stage, then lane.
  List<FlowStepVm> get ordered => [for (final s in stages) ...s];

  /// What follows the run's state word: `Run 12 · 3 min 10 s`, or
  /// `5 steps` for a flow that never ran.
  String get details => [
    if (number case final n?) S.current.flowRunNumber(n),
    if (elapsed case final e?) Formats.stepTime(e),
    if (number == null) S.current.flowStepsCount(steps.length),
  ].join(' · ');

  @override
  List<Object?> get props => [pipeline, number, state, elapsed, steps];
}
