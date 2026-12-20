import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/action_info.dart';
import 'package:models/catalog_category.dart';
import 'package:models/freshness.dart';
import 'package:models/grant.dart';
import 'package:models/known_link.dart';
import 'package:models/link_direction.dart';
import 'package:models/link_state.dart';
import 'package:models/param_spec.dart';
import 'package:models/peer.dart';
import 'package:models/peer_kind.dart';
import 'package:models/plain_value.dart';
import 'package:models/quarantine_entry.dart';
import 'package:models/site_node.dart';
import 'package:models/site_output.dart';
import 'package:models/site_pick.dart';
import 'package:models/site_reach.dart';
import 'package:models/upstream_state.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../redux/app_state.dart';
import 'decode/live_leaves.dart';
import 'decode/outputs.dart';
import 'freshness.dart';
import 'mappers/value_text.dart';
import 'rights.dart';

/// The action of a platform link's root that adds an upstream (ADR 0074
/// §3): a link whose tree offers it shows its upstreams on Sites.
const addUpstreamAction = 'add_upstream';

/// An action a node of an output's tree offers, as the inspector of Sites
/// offers it: its name, the broker's words for it, and what the user lacks
/// to run it (null: they may).
final class OfferedAction {
  const OfferedAction({
    required this.name,
    this.display,
    this.lack,
    this.asks = false,
    this.answers = false,
  });

  final String name;
  final String? display;
  final Lack? lack;

  /// It has parameters: a form asks for them.
  final bool asks;

  /// It answers with something to read (a test's verdict).
  final bool answers;
}

/// One upstream of a platform link (ADR 0074 §3): its node's name, its
/// own `status` and `error` words, read live, and what its node offers.
final class UpstreamFacts {
  const UpstreamFacts({
    required this.name,
    this.status,
    this.error,
    this.actions = const [],
  });

  final String name;
  final String? status;
  final String? error;
  final List<OfferedAction> actions;

  /// Its state, when [status] is a word of the link's own set; a word
  /// Studio does not know is shown as it came.
  UpstreamState? get state => switch (status) {
    final s? => UpstreamState.fromWire(s),
    null => null,
  };
}

/// What the tree of the output picked says (`peers.outputTree`, read when
/// it is picked): whether it takes a new upstream ([add]), its upstreams,
/// and what the link may reach ([grants]; null when the reader may not see
/// it).
final class OutputTreeFacts {
  const OutputTreeFacts({this.add, this.upstreams = const [], this.grants});

  final OfferedAction? add;
  final List<UpstreamFacts> upstreams;
  final List<Grant>? grants;

  /// The tree shows upstreams: it offers a new one, or has some.
  bool get hasUpstreams => add != null || upstreams.isNotEmpty;
}

/// What an output of the site shows (ADR 0056), read live: its title and
/// category, the state of its link (`sys/links/<id>/state`) and, from its
/// node, its own `status` and `error` words, when it last sent and what
/// waits.
final class OutputFacts {
  const OutputFacts({
    required this.title,
    this.category,
    this.linkState,
    this.status,
    this.error,
    this.lastSent,
    this.backlog,
    this.link = '',
    this.reportsSends = true,
    this.readsByGrant = false,
    this.commandsByGrant = false,
    this.tree,
  });

  final String title;
  final CatalogCategory? category;
  final LinkState? linkState;
  final String? status;
  final String? error;
  final DateTime? lastSent;
  final int? backlog;

  /// The link: its node is `downstream/<link>`.
  final String link;

  /// It shows when it last sent and what waits: an `out` link (ADR 0056
  /// §4: a platform link, history sync); a two-way one (file stores,
  /// messaging) does not, and "nothing sent yet" would not be true of it.
  final bool reportsSends;

  /// A platform link (ADR 0074): it reads only what an operator grants
  /// it, and ([commandsByGrant]) sets points only under a `write` grant.
  final bool readsByGrant;
  final bool commandsByGrant;

  /// What its tree says; null on the map, and in the inspector until it
  /// is read.
  final OutputTreeFacts? tree;

  /// It reads nothing yet: a platform link whose grants were read and
  /// give `read` nowhere.
  bool get readsNothing =>
      readsByGrant &&
      (tree?.grants?.every((g) => g.level < Perm.read) ?? false);
}

/// One node of the Sites map, with what its line says: a peer's [status]
/// or [detail] (a device's address, the site a relayed one comes through),
/// a [count] (the sites a broker below relays, the relays of a waiting
/// broker) and an output's [output] facts.
final class SiteMapNode {
  const SiteMapNode({
    required this.pick,
    required this.name,
    this.parent,
    this.offline = false,
    this.connected = false,
    this.status,
    this.detail,
    this.count = 0,
    this.waitingBroker = false,
    this.notRead = false,
    this.selected = false,
    this.output,
  });

  final SitePick pick;
  final String name;

  /// The node it hangs from; null for the top row.
  final SitePick? parent;
  final bool offline;
  final bool connected;
  final String? status;
  final String? detail;
  final int count;

  /// A waiting node is a broker (else a link).
  final bool waitingBroker;

  /// The node was answered in a form Studio does not read: it is there by
  /// its name, and its line says so.
  final bool notRead;

  /// The node picked.
  final bool selected;

  /// What an output shows; null for any other node.
  final OutputFacts? output;

  SiteMapNode _picked(SitePick p) => SiteMapNode(
    pick: pick,
    name: name,
    parent: parent,
    offline: offline,
    connected: connected,
    status: status,
    detail: detail,
    count: count,
    waitingBroker: waitingBroker,
    notRead: notRead,
    selected: pick == p,
    output: output,
  );
}

/// What the inspector of Sites shows for the node picked.
sealed class SiteDetail {
  const SiteDetail(this.name, this.key);

  final String name;

  /// The node it is about, as the inspector writes it under its title.
  final String key;
}

/// This broker: its upstreams, the brokers and devices below, its version.
final class SelfDetail extends SiteDetail {
  const SelfDetail(
    super.name,
    super.key, {
    required this.connected,
    required this.upstreams,
    required this.below,
    required this.devices,
    this.version,
  });

  final bool connected;
  final List<String> upstreams;
  final int below;
  final int devices;
  final String? version;
}

/// An upstream broker, as `sys/upstream/<name>` says it.
final class UpstreamDetail extends SiteDetail {
  const UpstreamDetail(
    super.name,
    super.key, {
    required this.connected,
    this.url,
    this.status,
    this.allowConfig,
    this.allowFlowConfig,
  });

  final bool connected;
  final String? url;
  final String? status;
  final bool? allowConfig;
  final bool? allowFlowConfig;
}

/// A broker below and the sites it relays.
final class DownstreamDetail extends SiteDetail {
  const DownstreamDetail(super.name, super.key, {required this.relays});

  final int relays;
}

/// A connection that waits in quarantine, with the form of its `approve`
/// when it is a broker.
final class WaitingDetail extends SiteDetail {
  const WaitingDetail(super.name, super.key, {required this.entry, this.form});

  final QuarantineEntry entry;
  final IList<ParamSpec>? form;
}

/// A device of an external link.
final class DeviceDetail extends SiteDetail {
  const DeviceDetail(
    super.name,
    super.key, {
    required this.connected,
    required this.branch,
    this.device,
  });

  final bool connected;
  final String branch;
  final String? device;
}

/// A site relayed below, and the broker it comes through.
final class RelayedDetail extends SiteDetail {
  const RelayedDetail(super.name, super.key, {required this.through});

  final String through;
}

/// An output: a link whose data leaves the site (ADR 0056).
final class OutputDetail extends SiteDetail {
  const OutputDetail(super.name, super.key, {required this.facts});

  final OutputFacts facts;
}

extension OfferedOfDetail on SiteDetail? {
  /// The action [action] the upstream [upstream] of the output picked
  /// offers; null when another node is picked or it offers none.
  OfferedAction? offered(String upstream, String action) => switch (this) {
    OutputDetail(:final facts) =>
      facts.tree?.upstreams
          .where((u) => u.name == upstream)
          .expand((u) => u.actions)
          .where((a) => a.name == action)
          .firstOrNull,
    _ => null,
  };
}

/// What Sites shows, computed from the state.
final class _Sites with Selectors, StateAlone {
  _Sites(this.state);

  @override
  final AppState state;

  /// The values Sites watches while shown. `ShowSitesAction` keeps what
  /// it watched (`peers.watching`), so the very same keys are let go when
  /// it is hidden (a watch counts its readers). An output's leaves (ADR
  /// 0056) are watched by pattern on the link's own node
  /// (`downstream/<link>/…`), with the links' states; the `status` and
  /// `error` of the upstreams of the output picked, one level down, only
  /// while it is picked (ADR 0074).
  List<String> get sitesKeys => [
    '${site.root}/sys/version',
    '${site.root}/sys/upstream_connected',
    '${site.root}/sys/downstream_connected',
    '${site.root}/sys/links/*/state',
    for (final leaf in OutputLeaf.values)
      '${site.root}/downstream/*/${leaf.wire}',
    if (sitePicked case SitePick(node: SiteNode.output, :final name))
      for (final leaf in _upstreamLeaves)
        '${site.root}/downstream/$name/*/${leaf.wire}',
  ];

  static const List<OutputLeaf> _upstreamLeaves = [.status, .error];

  /// What the site on screen answered is live: a state read from it may be
  /// drawn as the state now (docs/design/specs/offline.md §2). Else every
  /// node whose state comes from it is drawn as not known (muted).
  bool get _fresh =>
      siteFreshnessOf(state, site.viewed ?? '') == Freshness.live;

  /// The broker of the site on screen answers (a cache does not make it
  /// offline).
  bool get _viewedAnswers => site.viewedAnswers;

  /// The broker of [s], a site below this one, answers.
  bool _answers(String s) => siteReachOf(state, s) == SiteReach.reached;

  /// What an output shows of [o], read live; [picked] with what its tree
  /// says. A leaf not of its shape was recorded where it arrived
  /// (`warnUnreadLive`): here it is no value.
  OutputFacts _facts(SiteOutput o, {bool picked = false}) {
    final at = '${site.root}/downstream/${o.path}';
    PlainValue? leaf(OutputLeaf l) => live.values['$at/${l.wire}']?.value;
    final known = KnownLink.ofDriver(o.row.driver);
    // the link's own word of its state, read while the site is not live,
    // says nothing of now (as [_tree]'s words); counts keep their value
    final fresh = _fresh;
    return OutputFacts(
      title: o.row.title,
      category: o.row.category,
      linkState: switch (links.table[o.row.link]) {
        final l? => stateOfLink(l),
        null => null,
      },
      status: fresh
          ? outputWordsSampleOf(leaf(.status), 'status').orNull
          : null,
      error: fresh ? outputWordsSampleOf(leaf(.error), 'error').orNull : null,
      lastSent: lastSentSampleOf(leaf(.lastSent)).orNull,
      backlog: backlogSampleOf(leaf(.backlog)).orNull,
      link: o.row.link,
      reportsSends: o.row.direction == LinkDirection.out,
      readsByGrant: known?.readsByGrant ?? false,
      commandsByGrant: known?.commandsByGrant ?? false,
      tree: picked ? _tree(o.row.link, at) : null,
    );
  }

  /// What the tree of the link [link] (its node [at]) says, from the read
  /// of the output picked; null until it is read.
  OutputTreeFacts? _tree(String link, String at) {
    final tree = peers.outputTree;
    if (tree == null || tree.link != link) {
      return null;
    }
    OfferedAction offered(String key, ActionInfo a) => OfferedAction(
      name: a.name,
      display: a.display,
      lack: site.lacks(a.level, key),
      asks: a.params.isNotEmpty,
      answers: a.result != null && a.result != 'void',
    );
    // a word read while the site is not live says nothing of now
    final fresh = _fresh;
    String? words(String key, OutputLeaf l) => fresh
        ? outputWordsSampleOf(
            live.values['$key/${l.wire}']?.value,
            l.wire,
          ).orNull
        : null;
    return OutputTreeFacts(
      add: switch (nodes.detail[at]?.actions.where(
        (a) => a.name == addUpstreamAction,
      )) {
        Iterable(:final firstOrNull?) when tree.adds => offered(
          at,
          firstOrNull,
        ),
        _ => null,
      },
      upstreams: [
        for (final name in tree.upstreams)
          UpstreamFacts(
            name: name,
            status: words('$at/$name', .status),
            error: words('$at/$name', .error),
            actions: [
              for (final a
                  in nodes.detail['$at/$name']?.actions ??
                      const IListConst<ActionInfo>([]))
                offered('$at/$name', a),
            ],
          ),
      ],
      grants: tree.grants?.unlock,
    );
  }

  /// The node of the output [o], hung from this broker ([self]). A link
  /// whose state is not read is not drawn offline.
  SiteMapNode _outputNode(SiteOutput o, SitePick self) {
    final f = _facts(o);
    final down =
        !_fresh || (f.linkState != null && f.linkState != LinkState.connected);
    return SiteMapNode(
      pick: SitePick(SiteNode.output, o.path),
      name: o.row.link,
      parent: self,
      connected: !down,
      offline: down,
      output: f,
    );
  }

  /// The outputs of the site, as the map draws them.
  List<SiteOutput> get _outputs => [...?peers.outputs];

  /// The node picked; this broker when none is.
  SitePick get sitePicked =>
      peers.selectedPeer ?? SitePick(SiteNode.self, site.viewed ?? '');

  List<Peer> get _peers => [for (final k in peers.view) ?peers.table[k]];

  List<QuarantineEntry> get _waiting => [
    for (final n in quarantine.view) ?quarantine.table[n],
  ];

  int _relays(String site, List<Peer> all) =>
      all.where((p) => p.kind == PeerKind.relayed && p.parent == site).length;

  /// The connections waiting to be let in, by their certificate's name.
  List<String> get sitesWaiting => [for (final q in _waiting) q.cn];

  /// What the user lacks to change `sys` (connect, issue a token, let one
  /// in, deauthorize).
  Lack? get sitesLack => site.lacks(Perm.config, '${site.root}/sys');

  /// The nodes of the map, in its rows' order.
  List<SiteMapNode> get siteMap {
    final viewed = site.viewed ?? '';
    final all = _peers;
    final waiting = _waiting;
    final self = SitePick(SiteNode.self, viewed);
    Iterable<Peer> of(PeerKind k) => all.where((p) => p.kind == k);
    final picked = sitePicked;
    return [
      for (final n in _nodes(viewed, all, waiting, self, of)) n._picked(picked),
    ];
  }

  List<SiteMapNode> _nodes(
    String viewed,
    List<Peer> all,
    List<QuarantineEntry> waiting,
    SitePick self,
    Iterable<Peer> Function(PeerKind) of,
  ) => [
    for (final p in of(PeerKind.upstream))
      SiteMapNode(
        pick: SitePick(SiteNode.upstream, p.site),
        name: p.site,
        connected: p.connected && _fresh,
        status: p.status,
        offline: !p.connected || !_fresh,
        notRead: p.unreadable,
      ),
    for (final o in _outputs) _outputNode(o, self),
    SiteMapNode(
      pick: self,
      name: viewed,
      parent: switch (of(PeerKind.upstream).firstOrNull) {
        final p? => SitePick(SiteNode.upstream, p.site),
        null => null,
      },
      offline: !_viewedAnswers,
    ),
    for (final p in of(PeerKind.downstream))
      SiteMapNode(
        pick: SitePick(SiteNode.downstream, p.site),
        name: p.site,
        count: _relays(p.site, all),
        parent: self,
        // its own `connected` above it, as the switcher reads it
        connected: _answers(p.site),
        offline: !_answers(p.site),
        notRead: p.unreadable,
      ),
    for (final q in waiting.whereType<QuarantineBroker>())
      SiteMapNode(
        pick: SitePick(SiteNode.waiting, q.node),
        name: q.cn,
        count: q.via.length,
        parent: self,
        waitingBroker: true,
      ),
    for (final p in of(PeerKind.device))
      SiteMapNode(
        pick: SitePick(SiteNode.device, p.site),
        name: p.site,
        detail: p.url,
        connected: p.connected && _fresh,
        offline: !p.connected || !_fresh,
        parent: self,
      ),
    for (final q in waiting)
      if (q is! QuarantineBroker)
        SiteMapNode(
          pick: SitePick(SiteNode.waiting, q.node),
          name: q.cn,
          parent: self,
          notRead: q is QuarantineNotRead,
        ),
    for (final p in of(PeerKind.relayed))
      SiteMapNode(
        pick: SitePick(SiteNode.relayed, p.site),
        name: p.site,
        detail: p.parent,
        connected: _answers(p.site),
        offline: !_answers(p.site),
        parent: SitePick(SiteNode.downstream, p.parent ?? ''),
      ),
  ];

  Peer? _peer(PeerKind kind, String name) =>
      _peers.where((p) => p.kind == kind && p.site == name).firstOrNull;

  /// What the inspector shows for the node picked; null for a quarantine
  /// entry that is gone.
  SiteDetail? get siteDetail {
    final root = site.root ?? '';
    final all = _peers;
    final SitePick(:node, :name) = sitePicked;
    return switch (node) {
      SiteNode.self => SelfDetail(
        name,
        '$root/sys',
        connected: _viewedAnswers,
        upstreams: [
          for (final p in all)
            if (p.kind == PeerKind.upstream) p.site,
        ],
        below: all.where((p) => p.kind == PeerKind.downstream).length,
        devices: all.where((p) => p.kind == PeerKind.device).length,
        version: switch (live.values['$root/sys/version']?.value) {
          null || PlainValueNothing() => null,
          final v => plainText(v),
        },
      ),
      SiteNode.upstream => UpstreamDetail(
        name,
        '$root/sys/upstream/$name',
        connected:
            _fresh && (_peer(PeerKind.upstream, name)?.connected ?? false),
        url: _peer(PeerKind.upstream, name)?.url,
        status: _peer(PeerKind.upstream, name)?.status,
        allowConfig: _peer(PeerKind.upstream, name)?.allowConfig,
        allowFlowConfig: _peer(PeerKind.upstream, name)?.allowFlowConfig,
      ),
      SiteNode.downstream => DownstreamDetail(
        name,
        '$root/downstream/$name',
        relays: _relays(name, all),
      ),
      SiteNode.waiting => switch (quarantine.table[name]) {
        null => null,
        final q => WaitingDetail(
          name,
          'sys/quarantine/$name',
          entry: q,
          form: switch (q) {
            QuarantineBroker() => quarantine.forms[name],
            QuarantineLink() || QuarantineNotRead() => null,
          },
        ),
      },
      SiteNode.device => DeviceDetail(
        name,
        'sys/links/$name',
        // the link's state as it was listed, while that is live
        connected: _fresh && links.table[name]?.state == LinkState.connected,
        device: links.table[name]?.device,
        branch: '$root/downstream/$name',
      ),
      SiteNode.relayed => RelayedDetail(
        name,
        'wy/$name',
        through: _peer(PeerKind.relayed, name)?.parent ?? '',
      ),
      SiteNode.output => switch (_outputs.where((o) => o.path == name)) {
        Iterable(:final firstOrNull?) => OutputDetail(
          firstOrNull.row.link,
          '$root/downstream/$name',
          facts: _facts(firstOrNull, picked: true),
        ),
        _ => null,
      },
    };
  }
}

// What Sites shows, as functions of the state: the selectors of
// `SelectPeers` (business/lib/redux/selectors.dart) call them.
List<String> sitesKeysOf(AppState s) => _Sites(s).sitesKeys;

SitePick sitePickedOf(AppState s) => _Sites(s).sitePicked;

List<String> sitesWaitingOf(AppState s) => _Sites(s).sitesWaiting;

Lack? sitesLackOf(AppState s) => _Sites(s).sitesLack;

List<SiteMapNode> siteMapOf(AppState s) => _Sites(s).siteMap;

SiteDetail? siteDetailOf(AppState s) => _Sites(s).siteDetail;
