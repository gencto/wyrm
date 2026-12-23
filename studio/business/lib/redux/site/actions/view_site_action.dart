import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/keys.dart';
import '../../app_state.dart';
import '../../assistant/models/assistant_state.dart';
import '../../backups/models/backups_state.dart';
import '../../broker_update/models/broker_update_state.dart';
import '../../common/action.dart';
import '../../flows/actions/follow_flows_action.dart';
import '../../historian/actions/follow_history_action.dart';
import '../../historian/models/historian_state.dart';
import '../../links/models/links_state.dart';
import '../../live/actions/unwatch_keys_action.dart';
import '../../nodes/models/nodes_state.dart';
import '../../tasks/models/tasks_state.dart';
import '../../updates/models/updates_state.dart';
import 'restore_answers_action.dart';
import 'save_answers_action.dart';

/// Shows [target] (a site the switcher offers): every screen's tables are
/// emptied and read again from `wy/<target>` (the links by
/// `SwitchSiteAction`, which runs this first); the tree's lists close, and
/// the lists and values History and Flows follow move to the new site.
class ViewSiteAction extends Action {
  ViewSiteAction(this.target);

  final String target;

  /// The new site's state and every step that follows it, told once when
  /// this action ends (studio-rules §9): the reloads start their own reads.
  @override
  AppState? reduce() {
    if (target == site.viewed) {
      return null;
    }
    deps.treeWatch.detachLists();
    // The tasks of the old site's agent stop coming: a late `~val` would
    // put its task back into the emptied table.
    deps.agentTasks.follow(null);
    final from = site.viewed;
    // The keys the Assistant watched on the site that was left (its Result
    // card): unwatched, not moved, since its tasks go with that site; the
    // finding nodes its drawer watched too (the drawer closes with the old
    // site's state).
    final assistantWatched = state.assistant.watched;
    final drawerWatched = state.assistant.drawerWatched;
    // what the site left showed is kept, before its tables are emptied
    // and its values dropped (offline.md §3); what the new one showed when
    // it was left comes back, stale, until it is read again
    dispatchSync(SaveAnswersAction(), notify: false);
    dispatchSync(_Viewed(target), notify: false);
    dispatchSync(RestoreAnswersAction(target), notify: false);
    afterSafely(() {
      if (assistantWatched.isNotEmpty) {
        dispatchSync(UnwatchKeysAction(assistantWatched), notify: false);
      }
      if (drawerWatched.isNotEmpty) {
        dispatchSync(UnwatchKeysAction(drawerWatched), notify: false);
      }
      for (final reload in deps.reloads) {
        reload(store);
      }
      // A shown History or Flows closes the old site's lists and values
      // and opens the new site's; their lists fill them again.
      dispatchSync(FollowHistoryAction(), notify: false);
      dispatchSync(FollowFlowsAction(), notify: false);
      if (from != null) {
        dispatchSync(_MoveWatched('wy/$from/', 'wy/$target/'), notify: false);
      }
    });
    return null;
  }
}

/// The state of site [target] in place of the one that was shown: what
/// belongs to a site is emptied, what belongs to the screen stays.
class _Viewed extends Action {
  _Viewed(this.target);

  final String target;

  @override
  AppState reduce() => state.copyWith(
    site: state.site.copyWith(current: target == site.name ? null : target),
    // What Explorer watches stays known, at the new site: `_MoveWatched`
    // moves those keys there, and a shown Explorer lets them go when its
    // keys change. Emptied, Explorer would watch nothing for the next node
    // it shows (owner report 2026-12-19: every point read "no value").
    nodes: NodesState(watching: _moved(state.nodes.watching)),
    // whether Links is on screen is the screen's, not the site's
    links: LinksState(tab: state.links.tab, shown: state.links.shown),
    quarantine: state.quarantine.copyWith(
      table: const IMapConst({}),
      view: const IListConst([]),
      selectedEntry: null,
    ),
    packages: state.packages.copyWith(
      table: const IMapConst({}),
      view: const IListConst([]),
    ),
    // Each site has its own block catalogue and flows. What a shown
    // screen follows (`follow`) is kept: `after` moves it to the new site.
    flows: state.flows.copyWith(
      blockTypes: const IListConst([]),
      table: const IMapConst({}),
      view: const IListConst([]),
      selectedFlow: null,
    ),
    // The update sheet, the backups and the broker update belong to the
    // site that was shown: a package of the same name on the other site
    // is another package, and `sys/backups` there has its own options.
    // A download that runs sees `downloading` cleared and stops.
    updates: const UpdatesState(),
    backups: const BackupsState(),
    brokerUpdate: const BrokerUpdateState(),
    historian: HistorianState(
      range: state.historian.range,
      follow: state.historian.follow,
    ),
    // The agent link, its tasks and what the person chose for a plan
    // (ticks, a refused approval) are the old site's: a task of central
    // shown on plant would read as plant's. What is typed, the panel and
    // whether the tab is shown stay; the reload reads the new site's.
    tasks: const TasksState(),
    assistant: AssistantState(
      draft: state.assistant.draft,
      panel: state.assistant.panel,
      shown: state.assistant.shown,
      readsProjects: state.assistant.readsProjects,
    ),
  );

  /// [keys] of the site on screen now, named under [target] instead.
  IList<String>? _moved(IList<String>? keys) {
    final from = 'wy/${site.viewed}/';
    return keys
        ?.map(
          (k) =>
              k.startsWith(from) ? 'wy/$target/${k.substring(from.length)}' : k,
        )
        .toIList();
  }
}

/// The keys a shown screen still watches on the site that was left
/// (`sys/links/*/state`, `sys/packages/*/*`, `sys/backups/*/*`, …) move to
/// the new site: the screen stays shown, so nothing would watch them again,
/// and its `onHide` later unwatches the keys of the site it is on then.
/// History and Flows moved their own before this runs.
///
/// The site switcher's keys do not move: they name the site logged into
/// and the brokers below it (`site.follow`), whatever site is on screen,
/// and they keep what they read. Moved to the viewed site they would
/// leave every broker without its `connected` value, so one that is away
/// would read as there.
class _MoveWatched extends Action {
  _MoveWatched(this.from, this.to);

  final String from;
  final String to;

  @override
  AppState? reduce() {
    if (!state.live.watched.keys.any((k) => k.startsWith(from))) {
      return null;
    }
    final kept = {...?state.site.follow?.values};
    var watched = const IMapConst<String, int>({}) as IMap<String, int>;
    void add(String key, int n) {
      if (n > 0) {
        watched = watched.add(key, (watched[key] ?? 0) + n);
      }
    }

    for (final e in state.live.watched.entries) {
      if (!e.key.startsWith(from)) {
        add(e.key, e.value);
        continue;
      }
      // the switcher's own reader of the key stays where it is
      final stays = kept.contains(e.key) ? 1 : 0;
      add(e.key, stays);
      add('$to${e.key.substring(from.length)}', e.value - stays);
    }
    final live = watched.keys.where((k) => k.startsWith(from)).toList();
    deps.liveValues.sync(watched.keys);
    return state.copyWith.live(
      watched: watched,
      values: state.live.values.removeWhere(
        (k, _) => k.startsWith(from) && !live.any((p) => keyMatches(p, k)),
      ),
    );
  }
}
