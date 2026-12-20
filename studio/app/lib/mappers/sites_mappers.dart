import 'package:business/wyrm/labels.dart';
import 'package:business/wyrm/sites.dart';
import 'package:models/quarantine_entry.dart';
import 'package:models/site_node.dart';
import 'package:models/site_pick.dart';
import 'package:models/upstream_state.dart';
import 'package:ui/charts/site_map.dart';
import 'package:ui/containers/upstream_card.dart';
import 'package:ui/pages/link_install_data.dart';
import 'package:ui/pages/sites_page.dart';

import '../common/forms.dart';
import 'link_install_mappers.dart';
import 'links_mappers.dart';
import 'rights_mappers.dart';

/// A node of the domain as the map draws it; a waiting one by what waits
/// (`broker`: a broker, else a link).
extension SitePickRef on SitePick {
  SiteRef ref({bool broker = false}) => SiteRef(switch (node) {
    SiteNode.self => .self,
    SiteNode.upstream => .upstream,
    SiteNode.output => .output,
    SiteNode.downstream => .downstream,
    SiteNode.waiting => broker ? .waitingBroker : .waitingLink,
    SiteNode.device => .device,
    SiteNode.relayed => .relayed,
  }, name);
}

/// A node of the map as the domain picks it.
extension SiteRefPick on SiteRef {
  SitePick get pick => SitePick(switch (kind) {
    SiteNodeKind.self => .self,
    SiteNodeKind.upstream => .upstream,
    SiteNodeKind.output => .output,
    SiteNodeKind.downstream => .downstream,
    SiteNodeKind.waitingBroker || SiteNodeKind.waitingLink => .waiting,
    SiteNodeKind.device => .device,
    SiteNodeKind.relayed => .relayed,
  }, name);
}

extension SiteMapNodeData on SiteMapNode {
  SiteNodeData get data => SiteNodeData(
    ref: pick.ref(broker: waitingBroker),
    name: name,
    parent: parent?.ref(),
    offline: offline,
    connected: connected,
    status: status,
    detail: detail,
    count: count,
    notRead: notRead,
    selected: selected,
    output: output?.data,
  );
}

extension OutputFactsData on OutputFacts {
  /// What an output shows, as `SitesPage` words it.
  SiteOutputData get data => SiteOutputData(
    title: title,
    link: link,
    category: category?.ui,
    linkState: linkState?.ui,
    reportsSends: reportsSends,
    readsByGrant: readsByGrant,
    commandsByGrant: commandsByGrant,
    readsNothing: readsNothing,
    grants: switch (tree?.grants) {
      final grants? => [
        for (final g in grants) GrantRightVm(g.level.access, g.key),
      ],
      null => null,
    },
    tree: switch (tree) {
      final t? when t.hasUpstreams => OutputTreeVm(
        add: t.add?.vm,
        upstreams: [for (final u in t.upstreams) u.card],
      ),
      _ => null,
    },
    status: status,
    error: error,
    lastSent: lastSent,
    backlog: backlog,
  );
}

extension OfferedActionVm on OfferedAction {
  /// The action as its button says it: the broker's words for it.
  NodeActionVm get vm => NodeActionVm(
    name: name,
    label: labelOf(name, display: display),
    disabled: lack?.disabled,
  );
}

extension UpstreamFactsCard on UpstreamFacts {
  /// An upstream of a platform link, as its card draws it.
  UpstreamCardVm get card => UpstreamCardVm(
    name: name,
    status: status,
    tone: switch (state) {
      UpstreamState.connected => .good,
      UpstreamState.connecting || UpstreamState.waiting => .warn,
      UpstreamState.failed => .bad,
      UpstreamState.disabled || null => .neutral,
    },
    error: error,
    actions: [for (final a in actions) a.vm],
  );
}

/// What the inspector shows, as `SitesPage` words it.
extension SiteDetailVmOf on SiteDetail {
  SiteDetailVm get vm => switch (this) {
    SelfDetail(:final name, :final key) && final d => SelfSiteVm(
      name,
      key,
      connected: d.connected,
      upstreams: d.upstreams,
      below: d.below,
      devices: d.devices,
      version: d.version,
    ),
    UpstreamDetail(:final name, :final key) && final d => UpstreamSiteVm(
      name,
      key,
      connected: d.connected,
      url: d.url,
      status: d.status,
      allowConfig: d.allowConfig,
      allowFlowConfig: d.allowFlowConfig,
    ),
    DownstreamDetail(:final name, :final key) && final d => DownstreamSiteVm(
      name,
      key,
      relays: d.relays,
    ),
    WaitingDetail(:final name, :final key, :final entry, :final form) =>
      switch (entry) {
        QuarantineLink(:final cn) => WaitingLinkSiteVm(name, key, cn: cn),
        QuarantineBroker(:final cn, :final via, key: final hash) =>
          WaitingBrokerSiteVm(
            name,
            key,
            cn: cn,
            via: via.unlock,
            hash: hash,
            fields: form == null ? null : paramFields(form),
          ),
        QuarantineNotRead(:final cn) => WaitingNotReadSiteVm(
          name,
          key,
          cn: cn,
        ),
      },
    DeviceDetail(:final name, :final key) && final d => DeviceSiteVm(
      name,
      key,
      branch: d.branch,
      connected: d.connected,
      device: d.device,
    ),
    RelayedDetail(:final name, :final key, :final through) => RelayedSiteVm(
      name,
      key,
      through: through,
    ),
    OutputDetail(:final name, :final key, :final facts) => OutputSiteVm(
      name,
      key,
      output: facts.data,
    ),
  };
}
