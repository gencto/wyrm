import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/plan_step.dart';
import 'package:models/step_kind.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import 'rights.dart';

/// What the person decides for one step of a plan that waits (ADR 0049
/// §2–4).
final class StepChoice {
  const StepChoice({
    required this.n,
    this.ticked,
    this.byAgent = false,
    this.locked,
    this.needs,
  });

  /// The step's number in the plan, from 1.
  final int n;

  /// The step's tick: null when the person signs nothing for it (it reads
  /// only, or it runs with the agent's key).
  final bool? ticked;

  /// The step changes something and needs no human here: the link runs it
  /// with the agent's own key once the plan is approved. It has no tick and
  /// cannot be left out (only with a step it needs, [needs]).
  final bool byAgent;

  /// Why the tick cannot be set: the level the user lacks on the step's
  /// request key.
  final Lack? locked;

  /// The step it needs (`after`) that is left out: this one is skipped
  /// with it.
  final int? needs;

  /// The run leaves the step out.
  bool get skipped => needs != null || ticked == false;

  /// The step changes something and runs once the plan is approved: ticked,
  /// or run with the agent's key.
  bool get runs => !skipped && ((ticked ?? false) || byAgent);
}

/// The key a step's token is good for: `<node>/~set` or
/// `<node>/~act/<action>` (the gateway signs one token per request key).
String requestKey(PlanStep s) => switch (s.kind) {
  StepKind.set => '${s.key}/~set',
  StepKind.deploy => '${s.key}/~act/deploy',
  _ => '${s.key}/~act/${s.action ?? ''}',
};

/// Why the user may not sign step [s]: the level lacked on its request
/// key or, for a flow, on one of its command targets (the gateway signs a
/// proof for each with the user's rights, ADR 0008); null: they may.
Lack? _lackOf(PlanStep s, Lack? Function(Perm level, String key) lacks) =>
    lacks(s.level, requestKey(s)) ??
    s.flow?.targets.map((t) => lacks(t.level, t.key)).nonNulls.firstOrNull;

/// The choices of [plan], in its order.
///
/// A step that changes something has a tick when it needs a human
/// (`approval`), and always when the person does not decide for the task
/// ([decides]: the asker, or a user with `config` on the agent link):
/// such a person runs only what they sign. [lacks] says why the user may
/// not sign a step (`level`, request key), or null. A step whose `after`
/// names a step that is left out is left out too.
List<StepChoice> approvalOf(
  Iterable<PlanStep> plan, {
  required ISet<int> unticked,
  required bool decides,
  required Lack? Function(Perm level, String key) lacks,
}) {
  final out = <StepChoice>[];
  final skipped = <int>{};
  for (final s in plan) {
    final changes = s.kind.changes;
    final signs = changes && (s.approval || !decides);
    final locked = signs ? _lackOf(s, lacks) : null;
    final needs = s.after.where(skipped.contains).firstOrNull;
    final choice = StepChoice(
      n: s.n,
      ticked: signs
          ? locked == null && needs == null && !unticked.contains(s.n)
          : null,
      byAgent: changes && !signs,
      locked: locked,
      needs: needs,
    );
    if (choice.skipped) {
      skipped.add(s.n);
    }
    out.add(choice);
  }
  return out;
}

/// The ticks of a plan's choices.
extension TickedSteps on Iterable<StepChoice> {
  /// The numbers of the ticked steps, in the plan's order: what an
  /// approval names.
  List<int> get tickedSteps => [
    for (final c in this)
      if (c.ticked ?? false) c.n,
  ];

  /// How many steps are ticked.
  int get tickedCount => where((c) => c.ticked ?? false).length;

  /// Every change that runs once approved: the ticked steps, and those the
  /// agent runs with its own key (no tick, cannot be left out).
  int get runCount => where((c) => c.runs).length;

  /// The changes the agent runs with its own key and that are not skipped.
  int get byAgentCount => where((c) => c.byAgent && !c.skipped).length;
}
