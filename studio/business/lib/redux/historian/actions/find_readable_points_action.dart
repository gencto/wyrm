import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/explorer.dart' show sectionOf;
import '../../app_state.dart';
import '../../common/action.dart';

/// History for a session that does not manage the watch groups (ADR 0062):
/// the points it may read whose values a watch records.
///
/// The watch groups are in `sys/history`, which such a role does not reach,
/// so the points are found where the role reaches: the tree of the site on
/// screen is walked by `children` from each section it reads
/// (`downstream`, `storage`, `dataflows`), breadth first, and every point
/// with `has_history` (spec 02, laid by the broker and the gateway) that
/// the session may read is kept. Every request is inside the role's reach.
/// The walk stops after [maxNodes] nodes or [maxDepth] levels
/// (`historian.readableCapped`). Its history is then read as Explorer's
/// trend reads it: with `read` on the point (ADR 0014 D2).
class FindReadablePointsAction extends Action with WaitingAction {
  /// Nodes asked for their children, at most.
  static const maxNodes = 2000;

  /// Levels below a section, at most.
  static const maxDepth = 8;

  static const _sections = ['downstream', 'storage', 'dataflows'];

  @override
  Future<AppState?> reduce() async {
    final root = site.root;
    if (root == null) {
      return null;
    }
    final api = deps.wyrm;
    final found = <String>[];
    var frontier = [
      for (final s in _sections)
        if (site.reaches(sectionOf(s), Perm.read)) '$root/$s',
    ];
    var asked = 0;
    var capped = false;
    for (var depth = 0; frontier.isNotEmpty; depth++) {
      if (depth > maxDepth) {
        capped = true;
        break;
      }
      final next = <String>[];
      for (final key in frontier) {
        if (asked >= maxNodes) {
          capped = true;
          break;
        }
        asked++;
        final List<Child> kids;
        try {
          kids = await api.children(key);
        } on WyrmException {
          // a branch that does not answer is left out
          continue;
        }
        for (final k in kids) {
          final child = '$key/${k.name}';
          if (k.meta.hasHistory ?? false) {
            if (site.mayRead('$child/~val')) {
              found.add(child);
            }
          }
          if (k.meta.isContainer) {
            next.add(child);
          }
        }
      }
      if (capped) {
        break;
      }
      frontier = next;
    }
    // the site on screen moved on while the walk ran
    if (site.root != root) {
      return null;
    }
    return state.copyWith.historian(
      readable: found.lock,
      readableCapped: capped,
    );
  }
}
