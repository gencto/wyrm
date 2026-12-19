import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/live_set.dart';
import 'package:models/site_choice.dart';
import 'package:models/site_relation.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/decode/peers.dart';
import '../../../wyrm/decode/unreadable.dart';
import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../live/actions/follow_action.dart';
import '../../problems/actions/add_problem_action.dart';

/// Fills the site switcher: the site logged into, every broker below it
/// (`downstream/<d>` of kind `wy:broker`, and theirs, at most [depth] hops)
/// and the brokers above it (`sys/upstream/<u>`). A site the user may not
/// list is left out, not reported.
class RetrieveSitesAction extends Action with WaitingAction {
  RetrieveSitesAction({this.depth = 4, super.quiet});

  @override
  Action again() => RetrieveSitesAction(depth: depth, quiet: quiet);

  final int depth;

  @override
  Future<AppState?> reduce() async {
    final home = site.name;
    if (home == null) {
      return null;
    }
    final api = deps.wyrm;
    final choices = <SiteChoice>[SiteChoice(site: home)];
    final seen = {home};
    final unread = Unread();
    var frontier = [_Hop(home, null)];
    // what the role does not reach is not asked (ADR 0062)
    final down = site.reaches(SiteSection.downstream, Perm.list);
    for (var hop = 0; down && hop < depth && frontier.isNotEmpty; hop++) {
      final next = <_Hop>[];
      for (final _Hop(site: s, :via) in frontier) {
        final List<Child> below;
        try {
          below = await api.children('wy/$s/downstream');
        } on WyrmException catch (e) {
          if (lostReach(e)) {
            // Its broker is not there: the sites listed below it before
            // stay, as their marks say (docs/design/specs/offline.md §4).
            for (final c in _below(s)) {
              if (seen.add(c.site)) {
                choices.add(c);
              }
            }
          }
          continue;
        }
        for (final c in below) {
          // a broker node this client cannot read is no site to choose;
          // the user is told of it
          final d = switch (brokerSiteOf(c)) {
            final read? => unread.take(
              read,
              name: '$s/downstream/${c.name}',
              where: 'wy/$s/downstream/${c.name}',
            ),
            null => null,
          };
          if (d != null && seen.add(d)) {
            choices.add(
              SiteChoice(
                site: d,
                relation: SiteRelation.downstream,
                via: via ?? s,
                parent: s,
                node: c.name,
              ),
            );
            next.add(_Hop(d, s == home ? null : s));
          }
        }
      }
      frontier = next;
    }
    try {
      final up = site.reaches(SiteSection.sys, Perm.list)
          ? await api.children('wy/$home/sys/upstream')
          : const <Child>[];
      for (final u in up) {
        if (seen.add(u.name)) {
          choices.add(
            SiteChoice(site: u.name, relation: SiteRelation.upstream),
          );
        }
      }
    } on WyrmException catch (e) {
      // No rights on sys: no upstream entries. A broker that is not there
      // keeps the ones listed before.
      if (lostReach(e)) {
        for (final c in site.choices) {
          if (c.relation == SiteRelation.upstream && seen.add(c.site)) {
            choices.add(c);
          }
        }
      }
    }
    if (unread.problem(key: 'wy/$home/downstream', call: const .known(.list))
        case final p?) {
      // told with what was read, in one state
      dispatchSync(AddProblemAction(p), notify: false);
    }
    final listed = choices.lock;
    final before = site.follow;
    if (before == null) {
      return state.copyWith.site(choices: listed);
    }
    // the switcher is on screen: the `connected` point of every broker
    // found is followed too, so a broker that goes away is shown as away
    final after = sitesLiveSet(home, listed);
    if (after != before) {
      dispatchSync(FollowAction(before, after), notify: false);
    }
    return state.copyWith.site(choices: listed, follow: after);
  }

  /// The sites listed before below [parent], hop by hop.
  List<SiteChoice> _below(String parent) {
    final under = {parent};
    final out = <SiteChoice>[];
    // the choices are listed hop by hop: a parent before its sites
    for (final c in site.choices) {
      if (c.parent case final p? when under.contains(p)) {
        under.add(c.site);
        out.add(c);
      }
    }
    return out;
  }
}

/// What the site switcher keeps live: the list of the home site's
/// `downstream` (a broker that comes or goes) and the point `connected`
/// of the brokers below the home site and below every broker of
/// [choices] that relays another.
LiveSet sitesLiveSet(String home, Iterable<SiteChoice> choices) => LiveSet(
  values: {
    home,
    for (final c in choices) ?c.parent,
  }.map((p) => 'wy/$p/downstream/*/connected').toIList(),
  lists: ['wy/$home/downstream'].lock,
);

/// A site to list the brokers below, and the site it is relayed through
/// (null: reached directly from the home site).
final class _Hop {
  const _Hop(this.site, this.via);

  final String site;
  final String? via;
}
