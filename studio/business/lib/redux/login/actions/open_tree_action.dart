import 'dart:async';
import 'dart:math' as math;

import 'package:async_redux/async_redux.dart';
import 'package:models/preload_step.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm, SiteSection;

import '../../../wyrm/explorer.dart' show sectionOf;

import '../../app_state.dart';
import '../../common/action.dart';
import '../../flows/actions/retrieve_block_types_action.dart';
import '../../flows/actions/retrieve_flows_action.dart';
import '../../links/actions/retrieve_links_action.dart';
import '../../nodes/actions/retrieve_nodes_action.dart';
import '../../site/actions/retrieve_sites_action.dart';
import 'set_preload_action.dart';
import 'start_preload_reads_action.dart';

/// The welcome after a log-in (docs/design/specs/login.md §5): reads, one
/// after the other, what the first screens need, so that moving between the
/// tree, the flows and the links does not wait on the broker:
///
/// 0. the tree root — the live lists of `downstream` (opened in the tree),
///    `dataflows` and `storage` (listed, not opened), until each answered;
/// 1. the flows (`RetrieveFlowsAction`);
/// 2. the flow block catalogue (`RetrieveBlockTypesAction`, once a session);
/// 3. the links (`RetrieveLinksAction`);
/// 4. the sites of the switcher (`RetrieveSitesAction`).
///
/// A step the role does not reach is left out, and the welcome does not
/// list it (ADR 0062): the flows and their blocks need `dataflows`, the
/// links need `sys`, and the tree lists only the sections the role
/// reaches.
///
/// Each step waits at most [perStep]; the whole welcome at most [atMost] and
/// at least [atLeast], so it neither flashes nor holds the user. A step that
/// does not finish in time goes on in the background; a step the deadline
/// reaches before it starts is started and not waited for. Every read is
/// quiet: a failure (rights the user does not have) opens no dialog, and the
/// screen that needs the data reads it again when it opens.
class OpenTreeAction extends Action {
  OpenTreeAction({
    this.atLeast = const Duration(milliseconds: 600),
    this.atMost = const Duration(seconds: 5),
    this.perStep = const Duration(seconds: 2),
  });

  final Duration atLeast;
  final Duration atMost;
  final Duration perStep;

  /// The tree sections read before Studio opens, when the role reaches
  /// them.
  static const sections = ['downstream', 'dataflows', 'storage'];

  /// The steps of a role that reaches everything.
  static const steps = 5;

  /// The sections of [sections] the role reaches.
  List<String> get _sections => [
    for (final s in sections)
      if (site.reaches(sectionOf(s), Perm.list)) s,
  ];

  /// The steps of the welcome the role reaches.
  List<PreloadStep> get _steps => [
    PreloadStep.tree,
    if (site.reaches(SiteSection.dataflows, Perm.list)) PreloadStep.flows,
    if (site.reaches(SiteSection.dataflows, Perm.read)) PreloadStep.blocks,
    if (site.reaches(SiteSection.sys, Perm.list)) PreloadStep.links,
    PreloadStep.sites,
  ];

  @override
  Future<AppState?> reduce() async {
    final root = site.root;
    if (root == null) {
      return null;
    }
    final clock = Stopwatch()..start();
    final shown = Future<void>.delayed(atLeast);
    final late = <int>[];
    final plan = _steps;
    final steps = plan.length;
    dispatchSync(SetPreloadAction(0, steps: plan));

    for (var i = 0; i < steps; i++) {
      final left = atMost - clock.elapsed;
      if (left > Duration.zero) {
        final wait = left < perStep ? left : perStep;
        final done = await _start(
          plan[i],
          root,
        ).timeout(wait, onTimeout: () => false);
        if (!done) {
          late.add(i);
        }
        dispatchSync(SetPreloadAction(i + 1, late: late));
        continue;
      }
      // The deadline: what has not started loads in the background (it
      // starts reads, it changes no state), told with the board's end.
      dispatchSync(
        StartPreloadReadsAction([
          for (var j = i; j < steps; j++) ?_action(plan[j], root),
        ]),
        notify: false,
      );
      late.addAll([for (var j = i; j < steps; j++) j]);
      dispatchSync(SetPreloadAction(steps, late: late));
      break;
    }

    await shown;
    return null;
  }

  /// The read of [step]; null for the block catalogue already read this
  /// session.
  ReduxAction<AppState>? _action(PreloadStep step, String root) =>
      switch (step) {
        PreloadStep.tree => RetrieveNodesAction(
          preload: [
            for (final s in _sections)
              if (s != 'downstream') s,
          ],
          quiet: true,
        ),
        PreloadStep.flows => RetrieveFlowsAction(quiet: true),
        PreloadStep.blocks when flows.blockTypes.isNotEmpty => null,
        PreloadStep.blocks => RetrieveBlockTypesAction(quiet: true),
        PreloadStep.links => RetrieveLinksAction(quiet: true),
        PreloadStep.sites => RetrieveSitesAction(quiet: true),
      };

  /// Starts [step]; completes with whether it finished well. The tree is
  /// done when each section it reads has answered its list, which comes
  /// after its read returns.
  Future<bool> _start(PreloadStep step, String root) async {
    final action = _action(step, root);
    if (action == null) {
      return true;
    }
    if (step != PreloadStep.tree) {
      return _ok(dispatchAndWait(action));
    }
    // It opens the live lists and returns; the lists answer later.
    await dispatchAndWait(action);
    final keys = [for (final s in _sections) '$root/$s'];
    try {
      await store.waitCondition(
        (_) => keys.every(nodes.listed.contains),
        timeoutMillis: math.max(1, atMost.inMilliseconds),
      );
      return true;
    } on TimeoutException {
      return false;
    } on StoreException {
      return false;
    }
  }

  static Future<bool> _ok(Future<ActionStatus> status) =>
      status.then((s) => s.isCompletedOk);
}
