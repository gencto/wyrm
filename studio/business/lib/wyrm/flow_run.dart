import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/flow_progress.dart';
import 'package:models/flow_run_state.dart';
import 'package:models/flow_step.dart';
import 'package:models/flow_step_state.dart';
import 'package:models/freshness.dart';
import 'package:models/live_value.dart';
import 'package:models/repeat_row.dart';

import 'decode/decoded.dart';
import 'decode/flow_progress.dart';
import 'flow_steps.dart';

/// One instance of a repeated step: its row number, the label of its row
/// and its own step.
final class StepInstanceRun extends Equatable {
  const StepInstanceRun({
    required this.row,
    required this.state,
    this.label,
    this.duration,
    this.message,
  });

  /// The row of the repeat's table it runs for, from 0: what identifies it.
  final int row;

  /// The cell of the repeat's `key` column; it only names the row.
  final String? label;

  /// Null: not known (the instance's step is not in the map).
  final FlowStepState? state;
  final Duration? duration;
  final String? message;

  @override
  List<Object?> get props => [row, label, state, duration, message];
}

/// One step of a flow in the run shown: where it is drawn (its
/// definition) and where it stands (the progress map).
final class StepRun extends Equatable {
  const StepRun({
    required this.step,
    required this.state,
    this.duration,
    this.message,
    this.count,
    this.total,
    this.instances = const IListConst([]),
  });

  final FlowStep step;

  /// Null: not known (no progress read, or it could not be read).
  final FlowStepState? state;

  /// How long it ran, or runs so far; null: it has not started.
  final Duration? duration;
  final String? message;

  /// A step with `total`: the `done` events counted, and the total.
  final int? count;
  final int? total;

  /// A repeated step's instances, in row order; none for another.
  final IList<StepInstanceRun> instances;

  @override
  List<Object?> get props => [
    step,
    state,
    duration,
    message,
    count,
    total,
    instances,
  ];
}

/// The last run of a flow's pipeline, as Studio shows it: the engine's
/// number, state and times (never worked out again here), and each step
/// of the definition in its place.
final class FlowRun extends Equatable {
  const FlowRun({
    required this.pipeline,
    required this.steps,
    this.number,
    this.state,
    this.stale = false,
    this.elapsed,
  });

  final String pipeline;

  /// Its number; null: it never ran (`run: 0`) or it is not known.
  final int? number;

  /// Null: not known — no value was read, or it could not be read
  /// (offline.md §2, rule 1).
  final FlowRunState? state;

  /// The value is held from before (offline.md §2, rule 2): shown with
  /// its mark, its state not taken as current.
  final bool stale;

  /// From its start to its end, or to now while it runs.
  final Duration? elapsed;
  final IList<StepRun> steps;

  /// A step (or the run) runs, live: its time moves on.
  bool get ticking =>
      !stale &&
      (state == FlowRunState.running ||
          steps.any((s) => s.state == FlowStepState.running));

  @override
  List<Object?> get props => [pipeline, number, state, stale, elapsed, steps];
}

/// The state of the step a `step`, `step_report` or action block reports
/// into, as its block on the canvas takes its colours; [state] null: not
/// known.
final class StepMark extends Equatable {
  const StepMark(this.state);

  final FlowStepState? state;

  @override
  List<Object?> get props => [state];
}

/// The mark of each reporter of [steps] in [run], by its engine node id
/// (`FlowSteps.reports`); none without a run.
IMap<String, StepMark> stepMarksOf(FlowSteps steps, FlowRun? run) {
  if (run == null) {
    return const IMapConst({});
  }
  final states = {for (final s in run.steps) s.step.name: s.state};
  return {
    for (final MapEntry(:key, value: name) in steps.reports.entries)
      if (states.containsKey(name)) key: StepMark(states[name]),
  }.lock;
}

/// The pattern of the progress values of every flow under [base]
/// (`wy/<site>/dataflows`): one subscription for all of them.
String progressPattern(String base) => '$base/*/progress/*';

/// The progress pattern of flow [flow] under [base]: its pipelines.
String flowProgressPattern(String base, String flow) =>
    '$base/$flow/progress/*';

/// Whether [key] is a progress value of a flow under [base]
/// (`<base>/<id>/progress/<pipeline>`).
bool isProgressKey(String base, String key) {
  if (!key.startsWith('$base/')) {
    return false;
  }
  final parts = key.substring(base.length + 1).split('/');
  return parts.length == 3 && parts[1] == _progress;
}

/// The node under a flow that holds its pipelines' progress.
const _progress = 'progress';

/// The pipeline the flow's run is shown for: `main` when it has steps
/// there, else the first other one by name ([flowStepsOf] orders them so).
/// One pipeline is shown; a switcher is not built (flow-progress.md §7).
String? shownPipelineOf(IList<FlowStep> steps) => steps.firstOrNull?.pipeline;

final _decoded = Expando<Decoded<FlowProgress>>('flow progress');

/// [value] (a `progress/<pipeline>` sample) decoded, once per sample.
Decoded<FlowProgress> progressOf(LiveValue value) =>
    _decoded[value] ??= flowProgressOf(value.value);

/// The run of [steps]' shown pipeline ([shownPipelineOf]) from its
/// `progress/<pipeline>` [value] (null: none read yet) of [freshness],
/// its running times at [now] (the screen's clock; a stale value's at the
/// time it was last sent); null when [steps] has none.
///
/// offline.md §2: a state is a status, so it is taken from a live value
/// only. A stale value keeps its run number, times and messages (values,
/// shown with the stale mark) and leaves every state not known; an
/// unknown freshness, no value, or one that cannot be read leaves all of
/// it not known.
FlowRun? flowRunOf(
  IList<FlowStep> steps, {
  required LiveValue? value,
  required Freshness freshness,
  required DateTime? now,
}) {
  final pipeline = shownPipelineOf(steps);
  if (pipeline == null) {
    return null;
  }
  final mine = [
    for (final s in steps)
      if (s.pipeline == pipeline) s,
  ];
  final p = value == null || freshness == Freshness.unknown
      ? null
      : progressOf(value).orNull;
  if (p == null) {
    return FlowRun(
      pipeline: pipeline,
      steps: [for (final s in mine) StepRun(step: s, state: null)].lock,
    );
  }
  final stale = freshness != Freshness.live;
  final at = stale ? value?.time : now;
  return FlowRun(
    pipeline: pipeline,
    number: p.run == 0 ? null : p.run,
    state: stale ? null : p.state,
    stale: stale,
    elapsed: _span(
      p.start,
      p.end,
      at,
      running: p.state == FlowRunState.running,
    ),
    steps: [for (final s in mine) _stepRun(s, p, at, live: !stale)].lock,
  );
}

StepRun _stepRun(
  FlowStep s,
  FlowProgress p,
  DateTime? at, {
  required bool live,
}) {
  FlowStepState? shown(FlowStepState state) => live ? state : null;
  if (s.repeated) {
    final r = p.repeated[s.name];
    return StepRun(
      step: s,
      state: shown(r?.state ?? FlowStepState.pending),
      instances: [
        for (final RepeatRow(:row, :step, :label)
            in r?.rows ?? const IListConst<RepeatRow>([]))
          switch (p.steps[step]) {
            final i? => StepInstanceRun(
              row: row,
              label: label,
              state: shown(i.state),
              duration: _span(
                i.start,
                i.end,
                at,
                running: i.state == FlowStepState.running,
              ),
              message: i.message,
            ),
            null => StepInstanceRun(row: row, label: label, state: null),
          },
      ].lock,
    );
  }
  if (s.copies.isNotEmpty) {
    final instances = [
      for (final RepeatRow(:row, :step, :label) in s.copies)
        switch (p.steps[step]) {
          final i? => StepInstanceRun(
            row: row,
            label: label,
            state: shown(i.state),
            duration: _span(
              i.start,
              i.end,
              at,
              running: i.state == FlowStepState.running,
            ),
            message: i.message,
          ),
          // A repeat inside the copy: its instances' aggregate.
          null => StepInstanceRun(
            row: row,
            label: label,
            // A copy the map does not name yet (a definition newer than
            // the run) waits.
            state: shown(p.repeated[step]?.state ?? FlowStepState.pending),
          ),
        },
    ].lock;
    return StepRun(
      step: s,
      state: shown(copiesStateOf([for (final i in instances) i.state])),
      instances: instances,
    );
  }
  final x = p.steps[s.name];
  if (x == null) {
    // A step the map does not name yet (a definition newer than the run)
    // waits.
    return StepRun(step: s, state: shown(FlowStepState.pending));
  }
  return StepRun(
    step: s,
    state: shown(x.state),
    duration: _span(
      x.start,
      x.end,
      at,
      running: x.state == FlowStepState.running,
    ),
    message: x.message,
    count: x.count,
    total: x.total ?? s.total,
  );
}

/// The state of a step over its copies (`each`, spec 06 0.2.47), worked
/// out as the engine does for the instances of a repeat (the `state` of an
/// entry of `repeated`; `wyrm-flow` `progress.rs`): running while one runs;
/// else failed when one failed; done when every copy is done or cancelled;
/// running when some are; else pending. The engine publishes no such
/// aggregate for copies: they are plain steps.
FlowStepState copiesStateOf(Iterable<FlowStepState?> states) {
  if (states.any((s) => s == FlowStepState.running)) {
    return FlowStepState.running;
  }
  if (states.any((s) => s == FlowStepState.failed)) {
    return FlowStepState.failed;
  }
  final finished = states
      .where((s) => s == FlowStepState.done || s == FlowStepState.cancelled)
      .length;
  if (finished > 0) {
    return finished == states.length
        ? FlowStepState.done
        : FlowStepState.running;
  }
  return FlowStepState.pending;
}

/// From [start] to [end], or to [at] while it runs; null when it has not
/// started or its end is not known.
Duration? _span(
  DateTime? start,
  DateTime? end,
  DateTime? at, {
  required bool running,
}) {
  final until = end ?? (running ? at : null);
  if (start == null || until == null) {
    return null;
  }
  final d = until.difference(start);
  return d.isNegative ? Duration.zero : d;
}
