import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/link_mode.dart';
import 'package:models/link_state.dart';
import 'package:models/peer.dart';
import 'package:models/peer_kind.dart';
import 'package:models/site_output.dart';
import 'package:models/site_relation.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/outputs.dart';
import '../../../wyrm/decode/peers.dart';
import '../../../wyrm/decode/unreadable.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../problems/actions/add_problem_action.dart';

/// Reads what the Sites map draws around the site on screen: its upstreams
/// (`sys/upstream/*` and their values), the ways its data leaves it
/// (`attr.outputs` of `sys/upstream`, ADR 0056; the built-in `uplink` by
/// its targets), the brokers below it (`downstream/*` of profile
/// `wy:broker`) and the sites they relay, and the devices of its external
/// links. Quarantine entries come from
/// `RetrieveQuarantineAction`. A broker node this client cannot read is
/// on the map by its name as one that was not read; the user is told
/// which (a toast and a line in Problems).
class RetrievePeersAction extends Action with WaitingAction {
  @override
  Future<AppState?> reduce() async {
    final root = site.root;
    final viewed = site.viewed;
    if (root == null || viewed == null) {
      return null;
    }
    final api = deps.wyrm;
    final peers = <Peer>[];
    final unread = Unread();

    final ups = await _children(api, '$root/sys/upstream');
    if (ups.isNotEmpty) {
      final values = await readValues(api, '$root/sys/upstream/*/*');
      final connected =
          unread.take(
            upstreamConnectedOf(
              await readValue(api, '$root/sys/upstream_connected'),
            ),
            name: 'sys/upstream_connected',
            where: '$root/sys',
          ) ??
          false;
      for (final u in ups) {
        final v = {
          for (final e in values.entries)
            if (e.key.startsWith('$root/sys/upstream/${u.name}/'))
              e.key.split('/').last: e.value,
        };
        final peer = unread.take(
          upstreamPeerOf(viewed, u.name, u.meta, v, anyConnected: connected),
          name: 'sys/upstream/${u.name}',
          where: '$root/sys/upstream/${u.name}',
        );
        // not read: on the map by its name, as one that was not read
        peers.add(
          peer ??
              Peer(
                site: u.name,
                kind: PeerKind.upstream,
                parent: viewed,
                unreadable: true,
              ),
        );
      }
    }

    final below = await _children(api, '$root/downstream');
    for (final c in below) {
      if (downstreamPeerOf(viewed, c) case final read?) {
        peers.add(
          unread.take(
                read,
                name: 'downstream/${c.name}',
                where: '$root/downstream/${c.name}',
              ) ??
              Peer(
                site: c.name,
                kind: PeerKind.downstream,
                parent: viewed,
                unreadable: true,
              ),
        );
      }
    }
    final outputs = await _outputs(api, root);
    for (final c in site.choices) {
      if (c.relation == SiteRelation.downstream &&
          c.via != null &&
          c.via != viewed) {
        peers.add(
          Peer(
            site: c.site,
            kind: PeerKind.relayed,
            parent: c.via,
            connected: true,
            via: [c.via!].lock,
          ),
        );
      }
    }
    for (final l in links.table.values) {
      if (l.mode == LinkMode.external) {
        peers.add(
          Peer(
            site: l.id,
            kind: PeerKind.device,
            parent: viewed,
            connected: l.state == LinkState.connected,
            url: l.device,
          ),
        );
      }
    }
    if (unread.problem(key: root, call: const .known(.list)) case final p?) {
      // told with what was read, in one state
      dispatchSync(AddProblemAction(p), notify: false);
    }
    return state.copyWith.peers(
      outputs: outputs,
      table: IMap<String, Peer>.fromValues(
        values: peers,
        keyMapper: (p) => '${p.kind.name}:${p.site}',
      ),
      view: [for (final p in peers) '${p.kind.name}:${p.site}'].lock,
    );
  }

  /// The ways data leaves the site (ADR 0056): the rows of `attr.outputs`
  /// of `sys/upstream`, a link built into the broker (`uplink`) once per
  /// target under its node (its `stats` aside), or once itself while it
  /// has none; null when the broker names no outputs (built before it, or
  /// a reader without the meta).
  static Future<IList<SiteOutput>?> _outputs(WyrmApi api, String root) async {
    final NodeMeta meta;
    try {
      meta = await api.meta('$root/sys/upstream');
    } on WyrmException {
      return null;
    }
    final rows = outputRowsOf(meta.attr);
    if (rows == null) {
      return null;
    }
    final out = <SiteOutput>[];
    for (final row in rows) {
      final targets = row.builtin
          ? [
              for (final t in await _children(
                api,
                '$root/downstream/${row.link}',
              ))
                if (t.name != _stats) t.name,
            ]
          : const <String>[];
      if (targets.isEmpty) {
        out.add(SiteOutput(row: row));
      }
      for (final t in targets) {
        out.add(SiteOutput(row: row, target: t));
      }
    }
    return out.lock;
  }

  /// The node of a built-in output's own counters, no target.
  static const _stats = 'stats';

  static Future<List<Child>> _children(WyrmApi api, String key) async {
    try {
      return await api.children(key);
    } on WyrmException {
      return const [];
    }
  }
}
