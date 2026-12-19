import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/node_detail.dart';
import 'package:models/output_tree.dart';
import 'package:models/site_node.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

import '../../../wyrm/decode/link_grants.dart';
import '../../../wyrm/decode/node_detail.dart';
import '../../../wyrm/failures.dart';
import '../../../wyrm/sites.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../site/actions/site_unreached_action.dart';

/// Reads the tree of the output picked on Sites (`peers.outputTree`): the
/// actions of its node (`downstream/<link>`), its upstreams when it offers
/// `add_upstream` (a platform link, ADR 0074: the folders under it that
/// name their `kind`, each with its own actions), and what it may reach
/// (`sys/links/<link>` `attr.grants`, ADR 0013; not read by a reader who
/// may not see it). The metas go to `nodes.detail`, where every form of a
/// node's action reads them.
///
/// Read when an output is picked, when Sites comes on screen with one
/// picked, and after an action on it. A node that does not answer (a link
/// that is not running) reads as a tree that offers nothing. The answer
/// of a pick that is no longer the one on screen is dropped.
class RetrieveOutputTreeAction extends Action {
  @override
  Future<AppState?> reduce() async {
    try {
      return await _read();
    } on WyrmException catch (e) {
      if (!lostReach(e)) {
        rethrow;
      }
      // Its broker is not there: the tree held stays, shown stale
      // (docs/design/specs/offline.md §4), not one that offers nothing.
      dispatchSync(SiteUnreachedAction(site.viewed ?? ''), notify: false);
      return null;
    }
  }

  Future<AppState?> _read() async {
    final root = site.root;
    final pick = peers.sitePicked;
    if (root == null || pick.node != SiteNode.output) {
      return null;
    }
    final link = pick.name;
    final api = deps.wyrm;
    final node = '$root/downstream/$link';
    final (own, reach) = await (
      _meta(api, node),
      _meta(api, '$root/sys/links/$link'),
    ).wait;
    final details = <NodeDetail>[if (own != null) nodeDetailOf(node, own)];
    final adds = details.any(
      (d) => d.actions.any((a) => a.name == addUpstreamAction),
    );
    final upstreams = <String>[];
    if (adds) {
      final folders = [
        for (final c in await _children(api, node))
          if (c.meta.ty == null) c.name,
      ].take(_mostUpstreams).toList();
      final metas = await Future.wait([
        for (final name in folders) _meta(api, '$node/$name'),
      ]);
      for (final (i, m) in metas.indexed) {
        // an upstream names its platform; the link's own folders do not
        if (m != null && m.attr?['kind'] != null) {
          upstreams.add(folders[i]);
          details.add(nodeDetailOf('$node/${folders[i]}', m));
        }
      }
    }
    if (site.root != root || peers.sitePicked != pick) {
      return null;
    }
    final grants = reach == null
        ? null
        : linkGrantsOf(reach.attr).orWarn('$root/sys/links/$link');
    return state.copyWith(
      peers: state.peers.copyWith(
        outputTree: OutputTree(
          link: link,
          adds: adds,
          upstreams: upstreams.lock,
          grants: grants,
        ),
      ),
      nodes: state.nodes.copyWith(
        detail: state.nodes.detail.addEntries([
          for (final d in details) MapEntry(d.key, d),
        ]),
      ),
    );
  }

  /// A link holds at most 16 upstreams (`docs/uplink.md`); Studio reads no
  /// more than this many folders of a tree that says otherwise.
  static const _mostUpstreams = 32;

  /// A node that does not answer reads as none; a broker lost is thrown.
  static Future<NodeMeta?> _meta(WyrmApi api, String key) async {
    try {
      return await api.meta(key);
    } on WyrmException catch (e) {
      if (lostReach(e)) {
        rethrow;
      }
      return null;
    }
  }

  static Future<List<Child>> _children(WyrmApi api, String key) async {
    try {
      return await api.children(key);
    } on WyrmException catch (e) {
      if (lostReach(e)) {
        rethrow;
      }
      return const [];
    }
  }
}
