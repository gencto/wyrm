import 'package:equatable/equatable.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../alerts/notice.dart';
import '../buttons/action_row.dart';
import '../buttons/button.dart';
import '../charts/site_map.dart';
import '../containers/catalog_words.dart';
import '../containers/detail_inspector.dart';
import '../containers/fact_grid.dart';
import '../containers/page_header.dart';
import '../containers/upstream_card.dart';
import '../forms/action_form.dart';
import '../forms/param_form.dart';
import '../indicators/app_icon.dart';
import '../indicators/status_pill.dart';
import '../models/disabled.dart';
import '../models/tone.dart';
import '../theme/extensions/colors.dart';
import '../theme/radii.dart';
import '../theme/spacing.dart';
import '../theme/typography.dart';
import 'link_install_data.dart';
import 'links_data.dart';

/// A node of the Sites map: what it is and its name.
final class SiteRef extends Equatable {
  const SiteRef(this.kind, this.name);

  final SiteNodeKind kind;
  final String name;

  @override
  List<Object?> get props => [kind, name];
}

/// An action of Sites' inspector.
enum SiteAct {
  /// `sys/tokens add`: a token for a site below.
  token,

  /// Quarantine and admission: Links › Quarantine.
  admission,

  /// `sys/upstream add`.
  connect,

  /// The site's own tree, in Explorer.
  open,

  /// A broker below loses its rights.
  deauthorize,

  /// A link waiting: decide in Links › Quarantine.
  decideInLinks,

  /// A link on another device: Links › On other devices.
  openInLinks,

  /// An output: its node in Explorer.
  output,

  /// Add output: Add a link narrowed to the outputs (ADR 0056).
  addOutput,

  /// A platform link: `add_upstream` of its node (ADR 0074).
  addUpstream,

  /// An output: `sys/links/<id>` ▸ `grant`, what it may read.
  grant,
}

/// What the inspector of an output asks for: it needs a form or a yes,
/// so the composer opens it.
sealed class OutputAsk extends Equatable {
  const OutputAsk(this.link);

  /// The output's link.
  final String link;
}

/// `add_upstream` of the link's node.
final class OutputAskAdd extends OutputAsk {
  const OutputAskAdd(super.link);

  @override
  List<Object?> get props => [link];
}

/// The action [action] of the upstream [upstream].
final class OutputAskAction extends OutputAsk {
  const OutputAskAction(super.link, this.upstream, this.action);

  final String upstream;
  final String action;

  @override
  List<Object?> get props => [link, upstream, action];
}

/// A grant for the link; [commands] when it also takes commands, which
/// need `write` (the form says so).
final class OutputAskGrant extends OutputAsk {
  const OutputAskGrant(super.link, {this.commands = false});

  final bool commands;

  @override
  List<Object?> get props => [link, commands];
}

/// What the tree of the output picked says: whether it takes a new
/// upstream ([add]) and its upstreams.
final class OutputTreeVm extends Equatable {
  const OutputTreeVm({this.add, this.upstreams = const []});

  final NodeActionVm? add;
  final List<UpstreamCardVm> upstreams;

  @override
  List<Object?> get props => [add, upstreams];
}

/// Where a link of Sites leads.
enum SiteGo {
  /// Links › Quarantine.
  quarantine,

  /// Links › On other devices.
  remote,

  /// The picked site's own tree, in Explorer.
  tree,

  /// The picked output's node, in Explorer.
  output,

  /// Add a link narrowed to the outputs, installing through `sys/upstream`
  /// (ADR 0056).
  addOutput,
}

/// What an output shows (ADR 0056): its title and category, the state of
/// its link, its own words, when it last sent and what waits; in the
/// inspector also what it may reach and, for a platform link (ADR 0074),
/// its upstreams.
final class SiteOutputData extends Equatable {
  const SiteOutputData({
    required this.title,
    required this.link,
    this.category,
    this.linkState,
    this.reportsSends = true,
    this.readsByGrant = false,
    this.commandsByGrant = false,
    this.readsNothing = false,
    this.grants,
    this.tree,
    this.status,
    this.error,
    this.lastSent,
    this.backlog,
  });

  /// The broker's title of it; empty when it has none.
  final String title;

  /// Its name in the inspector: its title, else its link.
  String get name => title.isEmpty ? link : title;

  /// Its link.
  final String link;
  final CatalogCategoryVm? category;

  /// The state of its link; null when not read yet.
  final LinkStateWord? linkState;

  /// It shows when it last sent and what waits (an `out` link); a two-way
  /// one does not, and its card says nothing of it.
  final bool reportsSends;

  /// A platform link: it reads only what it is granted, and
  /// ([commandsByGrant]) sets points only under a `write` grant.
  final bool readsByGrant;
  final bool commandsByGrant;

  /// Its grants were read and give `read` nowhere: it sends nothing.
  final bool readsNothing;

  /// What it may reach outside its own branch; null when not read (on
  /// the map, or by a reader who may not see it).
  final List<GrantRightVm>? grants;

  /// What its tree says; null on the map and until it is read.
  final OutputTreeVm? tree;

  /// The link's own words of its state and of its last error.
  final String? status;
  final String? error;
  final DateTime? lastSent;
  final int? backlog;

  /// Its node: `downstream/<link>`.
  String get node => 'downstream/$link';

  /// Its state as a word: the link's own, else the state of the link.
  String? get state => status ?? linkState?.label;

  /// When it last sent and what waits, as its card says it; empty for an
  /// output that does not say.
  String get sent => !reportsSends
      ? ''
      : [
          switch (lastSent) {
            final t? => S.current.outputSentAt(Formats.clockSeconds(t)),
            null => S.current.outputNothingSent,
          },
          if (backlog case final n?) S.current.outputWaiting(n),
        ].join(' · ');

  @override
  List<Object?> get props => [
    title,
    link,
    category,
    linkState,
    reportsSends,
    readsByGrant,
    commandsByGrant,
    readsNothing,
    grants,
    tree,
    status,
    error,
    lastSent,
    backlog,
  ];
}

/// One node of the map and what its line says: a peer's [status] or
/// [detail] (a device's address, the site a relayed one comes through), a
/// [count] (the sites a broker below relays, the relays of a waiting
/// broker) and what an [output] shows.
final class SiteNodeData extends Equatable {
  const SiteNodeData({
    required this.ref,
    required this.name,
    this.parent,
    this.offline = false,
    this.connected = false,
    this.status,
    this.detail,
    this.count = 0,
    this.notRead = false,
    this.selected = false,
    this.output,
  });

  final SiteRef ref;
  final String name;
  final SiteRef? parent;
  final bool offline;
  final bool connected;
  final String? status;
  final String? detail;
  final int count;

  /// The node was answered in a form Studio does not read.
  final bool notRead;

  /// The node picked.
  final bool selected;

  /// What an output shows; null for any other node.
  final SiteOutputData? output;

  @override
  List<Object?> get props => [
    ref,
    name,
    parent,
    offline,
    connected,
    status,
    detail,
    count,
    notRead,
    selected,
    output,
  ];
}

/// What the inspector shows for the node picked: its [name] and the key
/// written under its title.
sealed class SiteDetailVm extends Equatable {
  const SiteDetailVm(this.name, this.key);

  final String name;
  final String key;
}

/// This broker.
final class SelfSiteVm extends SiteDetailVm {
  const SelfSiteVm(
    super.name,
    super.key, {
    this.connected = false,
    this.upstreams = const [],
    this.below = 0,
    this.devices = 0,
    this.version,
  });

  final bool connected;
  final List<String> upstreams;
  final int below;
  final int devices;
  final String? version;

  @override
  List<Object?> get props => [
    name,
    key,
    connected,
    upstreams,
    below,
    devices,
    version,
  ];
}

/// An upstream broker.
final class UpstreamSiteVm extends SiteDetailVm {
  const UpstreamSiteVm(
    super.name,
    super.key, {
    this.connected = false,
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

  @override
  List<Object?> get props => [
    name,
    key,
    connected,
    url,
    status,
    allowConfig,
    allowFlowConfig,
  ];
}

/// A broker below.
final class DownstreamSiteVm extends SiteDetailVm {
  const DownstreamSiteVm(super.name, super.key, {this.relays = 0});

  final int relays;

  @override
  List<Object?> get props => [name, key, relays];
}

/// A connection waiting in quarantine: a link, a downstream broker (with
/// the [WaitingBrokerSiteVm.fields] of its `approve`), or an entry Studio
/// could not read.
sealed class WaitingSiteVm extends SiteDetailVm {
  const WaitingSiteVm(super.name, super.key, {required this.cn});

  final String cn;
}

/// A link's certificate, decided in Links.
final class WaitingLinkSiteVm extends WaitingSiteVm {
  const WaitingLinkSiteVm(super.name, super.key, {required super.cn});

  @override
  List<Object?> get props => [name, key, cn];
}

/// A downstream broker asking for Authorize.
final class WaitingBrokerSiteVm extends WaitingSiteVm {
  const WaitingBrokerSiteVm(
    super.name,
    super.key, {
    required super.cn,
    this.via = const [],
    this.hash,
    this.fields,
  });

  final List<String> via;

  /// The key hash to compare.
  final String? hash;
  final List<ParamFieldVm>? fields;

  @override
  List<Object?> get props => [name, key, cn, via, hash, fields];
}

/// An entry Studio could not read: what waits is not known.
final class WaitingNotReadSiteVm extends WaitingSiteVm {
  const WaitingNotReadSiteVm(super.name, super.key, {required super.cn});

  @override
  List<Object?> get props => [name, key, cn];
}

/// A device of an external link.
final class DeviceSiteVm extends SiteDetailVm {
  const DeviceSiteVm(
    super.name,
    super.key, {
    required this.branch,
    this.connected = false,
    this.device,
  });

  final String branch;
  final bool connected;
  final String? device;

  @override
  List<Object?> get props => [name, key, branch, connected, device];
}

/// A site relayed below.
final class RelayedSiteVm extends SiteDetailVm {
  const RelayedSiteVm(super.name, super.key, {required this.through});

  final String through;

  @override
  List<Object?> get props => [name, key, through];
}

/// An output: a way the site's data leaves it (ADR 0056).
final class OutputSiteVm extends SiteDetailVm {
  const OutputSiteVm(super.name, super.key, {required this.output});

  final SiteOutputData output;

  @override
  List<Object?> get props => [name, key, output];
}

/// What Sites draws.
final class SitesVm extends Equatable {
  const SitesVm({
    required this.site,
    this.nodes = const [],
    this.waiting = const [],
    this.detail,
    this.lack,
    this.busy = false,
    this.outputs = false,
  });

  final String site;
  final List<SiteNodeData> nodes;

  /// The certificates waiting to be let in.
  final List<String> waiting;
  final SiteDetailVm? detail;

  /// What the user lacks to change `sys`.
  final Disabled? lack;
  final bool busy;

  /// The broker names the ways its data leaves it (ADR 0056): Add output
  /// is offered.
  final bool outputs;

  @override
  List<Object?> get props => [
    site,
    nodes,
    waiting,
    detail,
    lack,
    busy,
    outputs,
  ];
}

/// Board *Studio · Sites* (and its shapes Chain, Star, Two upstreams): a
/// header with Connect to an upstream and Token for a site below, the
/// waiting banner, the map with its legend, and the inspector of the
/// selected node.
class SitesPage extends StatelessWidget {
  const SitesPage({
    required this.vm,
    required this.onNode,
    required this.onConnect,
    required this.onToken,
    required this.onGo,
    required this.onDeauthorize,
    required this.onApprove,
    required this.onReject,
    required this.onOutput,
    super.key,
  });

  final SitesVm vm;
  final ValueChanged<SiteRef> onNode;
  final VoidCallback onConnect;
  final VoidCallback onToken;

  /// A link to another workspace (Review, an inspector's row).
  final ValueChanged<SiteGo> onGo;

  /// The broker below picked loses its rights (asked first by the caller).
  final VoidCallback onDeauthorize;

  /// The waiting broker's form, approved.
  final FormSubmit onApprove;
  final VoidCallback onReject;

  /// The output picked asks for a form or a yes: a new upstream, an
  /// action of one, a grant.
  final ValueChanged<OutputAsk> onOutput;

  /// What a row of the inspector does.
  void _act(SiteAct a) => switch (a) {
    SiteAct.token => onToken(),
    SiteAct.connect => onConnect(),
    SiteAct.deauthorize => onDeauthorize(),
    SiteAct.admission || SiteAct.decideInLinks => onGo(SiteGo.quarantine),
    SiteAct.openInLinks => onGo(SiteGo.remote),
    SiteAct.open => onGo(SiteGo.tree),
    SiteAct.output => onGo(SiteGo.output),
    SiteAct.addOutput => onGo(SiteGo.addOutput),
    SiteAct.addUpstream => _ask(OutputAskAdd.new),
    SiteAct.grant => _ask(
      (link) =>
          OutputAskGrant(link, commands: _output?.commandsByGrant ?? false),
    ),
  };

  /// The output picked; null when another node is.
  SiteOutputData? get _output => switch (vm.detail) {
    OutputSiteVm(:final output) => output,
    _ => null,
  };

  /// Asks [ask] for the output picked.
  void _ask(OutputAsk Function(String link) ask) {
    if (_output case final o?) {
      onOutput(ask(o.link));
    }
  }

  String _sub(SiteNodeData n) {
    final s = S.current;
    if (n.notRead) {
      return s.waitNotRead;
    }
    return switch (n.ref.kind) {
      SiteNodeKind.upstream =>
        n.connected ? s.yourUpstream : (n.status ?? s.stateOffline),
      // its category and its state: the name keeps the card's width
      SiteNodeKind.output => [
        ?n.output?.category?.label,
        ?n.output?.state,
      ].join(' · '),
      SiteNodeKind.self => s.thisBroker,
      SiteNodeKind.downstream =>
        n.count == 0 ? s.downstream : s.relaysSites(n.count),
      SiteNodeKind.waitingBroker =>
        n.count == 0 ? s.asksToJoin : s.asksToJoinRelays(n.count),
      SiteNodeKind.device => n.detail ?? '',
      SiteNodeKind.waitingLink => s.newCertificate,
      SiteNodeKind.relayed => s.viaSite(n.detail ?? ''),
    };
  }

  String? _tag(SiteNodeKind kind) => switch (kind) {
    SiteNodeKind.self => S.current.youTag,
    SiteNodeKind.output ||
    SiteNodeKind.upstream ||
    SiteNodeKind.downstream ||
    SiteNodeKind.waitingBroker ||
    SiteNodeKind.device ||
    SiteNodeKind.waitingLink ||
    SiteNodeKind.relayed => null,
  };

  List<SiteNodeVm<SiteRef>> get _nodes => [
    for (final n in vm.nodes)
      SiteNodeVm(
        id: n.ref,
        name: n.name,
        kind: n.ref.kind,
        sub: _sub(n),
        // a small node draws no line under its name: the tag says it
        tag: n.notRead ? S.current.whyNotRead : _tag(n.ref.kind),
        note: n.output?.sent ?? '',
        parent: n.parent,
        offline: n.offline,
        selected: n.selected,
      ),
  ];

  static StatusPillVm _connected(bool on) => on
      ? StatusPillVm(label: S.current.stateConnected, tone: Tone.good)
      : StatusPillVm(label: S.current.stateOffline, tone: Tone.neutral);

  ActionRowVm<SiteAct> _row(
    SiteAct id,
    AppIcon icon,
    String title,
    String note,
    String code, {
    Tone tone = Tone.neutral,
    bool locked = false,
    String? reason,
  }) => ActionRowVm(
    id: id,
    icon: icon,
    title: title,
    description: note,
    code: code,
    tone: tone,
    disabledReason: reason ?? (locked ? vm.lack?.text : null),
  );

  DetailInspectorVm<SiteAct>? get _inspector {
    final s = S.current;
    return switch (vm.detail) {
      null => null,
      SelfSiteVm(:final name, :final key) && final d => DetailInspectorVm(
        eyebrow: s.thisBroker,
        title: name,
        pill: _connected(d.connected),
        keyName: key,
        facts: [
          FactVm(
            label: s.factUpstreams,
            value: d.upstreams.isEmpty
                ? s.noUpstream(name)
                : d.upstreams.join(', '),
          ),
          FactVm(
            label: s.factBelow,
            value: s.brokersDevices(d.below, d.devices),
          ),
          if (d.version case final v?)
            FactVm(label: s.factVersion, value: 'wyrmd $v'),
        ],
        groups: [
          ActionGroupVm(
            label: s.letOthersIn,
            actions: [
              _row(
                SiteAct.token,
                AppIcon.actionKey,
                s.tokenForBelow,
                s.tokenNote,
                'sys/tokens add',
                tone: Tone.ember,
                locked: true,
              ),
              _row(
                SiteAct.admission,
                AppIcon.actionLock,
                s.quarantineAndAdmission,
                s.quarantineAndAdmissionNote,
                'enable_quarantine',
              ),
            ],
          ),
          ActionGroupVm(
            label: s.goUp,
            actions: [
              _row(
                SiteAct.connect,
                AppIcon.actionUp,
                s.connectUpstream,
                s.connectNote(name),
                'sys/upstream add',
                locked: true,
              ),
              if (vm.outputs)
                _row(
                  SiteAct.addOutput,
                  AppIcon.uiAdd,
                  s.addOutput,
                  s.addOutputNote,
                  'add_output',
                  locked: true,
                ),
            ],
          ),
        ],
      ),
      UpstreamSiteVm(:final name, :final key) && final d => DetailInspectorVm(
        eyebrow: s.upstreamBroker,
        title: name,
        pill: _connected(d.connected),
        keyName: key,
        facts: [
          if (d.url case final u?) FactVm(label: 'URL', value: u, mono: true),
          if (d.status case final st?) FactVm(label: s.factStatus, value: st),
          if (d.allowConfig case final a?)
            FactVm(label: s.factAllowConfig, value: a ? s.yes : s.no),
          if (d.allowFlowConfig case final a?)
            FactVm(label: s.factAllowFlowConfig, value: a ? s.yes : s.no),
        ],
        footer: s.upstreamFooter,
      ),
      DownstreamSiteVm(:final name, :final key) && final d => DetailInspectorVm(
        eyebrow: s.downstreamBroker,
        title: name,
        pill: _connected(true),
        keyName: key,
        facts: [
          FactVm(
            label: s.factRelays,
            value: d.relays == 0 ? s.downstream : s.relaysSites(d.relays),
          ),
          FactVm(label: s.factTree, value: 'wy/$name', mono: true),
        ],
        groups: [
          ActionGroupVm(
            label: s.groupWork,
            actions: [
              _row(
                SiteAct.open,
                AppIcon.wsExplorer,
                s.openItsTree,
                s.openItsTreeNote(name),
                'wy/$name',
              ),
              _row(
                SiteAct.deauthorize,
                AppIcon.actionBlock,
                s.actDeauthorize,
                s.deauthorizeBrokerNote,
                'deauthorize',
                tone: Tone.warn,
                locked: true,
              ),
            ],
          ),
        ],
      ),
      WaitingSiteVm(:final key, :final cn) && final d => DetailInspectorVm(
        eyebrow: switch (d) {
          WaitingNotReadSiteVm() => s.waitNotRead,
          WaitingBrokerSiteVm() => s.brokerWaiting,
          WaitingLinkSiteVm() => s.waitingInQuarantine,
        },
        title: cn,
        pill: StatusPillVm(
          label: s.stateWaiting,
          tone: Tone.warn,
          mark: .ring,
        ),
        keyName: key,
        facts: [
          if (d case WaitingBrokerSiteVm(:final via) when via.isNotEmpty)
            FactVm(label: s.factRelays, value: via.join(', '), mono: true),
          if (d case WaitingBrokerSiteVm(hash: final k?))
            FactVm(label: s.factKey, value: k, mono: true),
        ],
        form: switch (d) {
          WaitingBrokerSiteVm(:final fields?) => InspectorFormVm(
            id: d.name,
            label: s.letTheBrokerIn,
            fields: fields,
            submit: s.approve,
            secondary: s.reject,
            note: s.approveBrokerNote,
            disabledReason: vm.lack?.text,
          ),
          WaitingBrokerSiteVm() ||
          WaitingLinkSiteVm() ||
          WaitingNotReadSiteVm() => null,
        },
        groups: switch (d) {
          WaitingBrokerSiteVm() => const [],
          WaitingLinkSiteVm() || WaitingNotReadSiteVm() => [
            ActionGroupVm(
              label: s.groupWork,
              actions: [
                _row(
                  SiteAct.decideInLinks,
                  AppIcon.wsLinks,
                  s.decideInLinks,
                  s.decideInLinksNote,
                  'sys/quarantine',
                ),
              ],
            ),
          ],
        },
      ),
      DeviceSiteVm(:final name, :final key) && final d => DetailInspectorVm(
        eyebrow: s.runsOnAnotherDevice,
        title: name,
        pill: _connected(d.connected),
        keyName: key,
        facts: [
          if (d.device case final dv?)
            FactVm(label: s.factDevice, value: dv, mono: true),
          FactVm(label: s.factBranch, value: d.branch, mono: true),
        ],
        groups: [
          ActionGroupVm(
            label: s.groupWork,
            actions: [
              _row(
                SiteAct.openInLinks,
                AppIcon.wsLinks,
                s.openInLinks,
                s.openInLinksNote,
                'sys/links',
              ),
            ],
          ),
        ],
      ),
      RelayedSiteVm(:final name, :final key) && final d => DetailInspectorVm(
        eyebrow: s.siteRelayedBelow,
        title: name,
        keyName: key,
        facts: [FactVm(label: s.factThrough, value: d.through)],
        groups: [
          ActionGroupVm(
            label: s.groupWork,
            actions: [
              _row(
                SiteAct.open,
                AppIcon.wsExplorer,
                s.openItsTree,
                s.openItsTreeNote(name),
                'wy/$name',
              ),
            ],
          ),
        ],
        footer: s.relayedFooter,
      ),
      OutputSiteVm(:final key, :final output) => DetailInspectorVm(
        eyebrow: s.outputEyebrow,
        title: output.name,
        pill: switch (output.linkState) {
          final st? => StatusPillVm(label: st.label, tone: st.tone),
          null => null,
        },
        keyName: key,
        facts: [
          if (output.category case final cat?)
            FactVm(label: s.factCategory, value: cat.label),
          FactVm(label: s.factLink, value: output.link, mono: true),
          if (output.status case final st?)
            FactVm(label: s.factStatus, value: st),
          if (output.reportsSends)
            FactVm(
              label: s.factLastSent,
              value: switch (output.lastSent) {
                final t? => Formats.dateTimeSeconds(t),
                null => s.outputNothingSent,
              },
            ),
          if (output.backlog case final n?)
            FactVm(label: s.factBacklog, value: Formats.count(n)),
          if (output.error case final e?) FactVm(label: s.factError, value: e),
          if (output.grants case final grants?
              when output.readsByGrant || grants.isNotEmpty)
            FactVm(
              label: s.factAccess,
              value: grants.isEmpty
                  ? s.outputNoAccess
                  : [
                      for (final g in grants)
                        s.outputAccessOn(g.level.label, g.path),
                    ].join('\n'),
            ),
        ],
        notices: [
          if (output.readsNothing)
            NoticeVm(
              tone: Tone.warn,
              message: [
                s.outputReadsNothing,
                if (output.commandsByGrant) s.outputCommandsNeedWrite,
              ].join(' '),
            ),
        ],
        upstreams: switch (output.tree) {
          OutputTreeVm(:final add, :final upstreams)
              when add != null || upstreams.isNotEmpty =>
            InspectorUpstreamsVm(
              label: upstreams.isEmpty
                  ? s.outputUpstreams
                  : s.outputUpstreamsCount(upstreams.length),
              empty: s.outputNoUpstreams,
              cards: upstreams,
            ),
          _ => null,
        },
        groups: [
          ActionGroupVm(
            label: s.groupWork,
            actions: [
              if (output.tree?.add case final add?)
                _row(
                  SiteAct.addUpstream,
                  AppIcon.uiAdd,
                  add.label,
                  s.outputAddUpstreamNote,
                  add.name,
                  tone: output.tree!.upstreams.isEmpty
                      ? Tone.ember
                      : Tone.neutral,
                  reason: add.disabledReason,
                ),
              if (output.readsByGrant)
                _row(
                  SiteAct.grant,
                  AppIcon.actionGrant,
                  s.actGrant,
                  s.outputGrantNote,
                  'grant',
                  tone: output.readsNothing ? Tone.ember : Tone.neutral,
                  locked: true,
                ),
              _row(
                SiteAct.output,
                AppIcon.wsExplorer,
                s.openInExplorer,
                s.outputNote,
                output.node,
              ),
            ],
          ),
        ],
      ),
    };
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final reason = vm.lack?.text;
    final body = ListView(
      padding: Insets.workspace,
      children: [
        PageHeader(
          title: S.current.sitesAround(vm.site),
          subtitle: S.current.sitesSubtitle(vm.site),
          trailing: Row(
            mainAxisSize: .min,
            spacing: AppSpacing.sm,
            children: [
              Button.secondary(
                label: S.current.connectUpstream,
                icon: AppIcon.actionUp,
                disabledReason: reason,
                onPressed: reason == null ? onConnect : null,
              ),
              if (vm.outputs)
                Button.secondary(
                  label: S.current.addOutput,
                  icon: AppIcon.uiAdd,
                  disabledReason: reason,
                  onPressed: reason == null
                      ? () => onGo(SiteGo.addOutput)
                      : null,
                ),
            ],
          ),
        ),
        Gaps.underButtons,
        Align(
          alignment: .centerLeft,
          child: Button.secondary(
            label: S.current.tokenForBelow,
            icon: AppIcon.actionKey,
            disabledReason: reason,
            onPressed: reason == null ? onToken : null,
          ),
        ),
        if (vm.waiting.isNotEmpty) ...[
          Gaps.md,
          Container(
            padding: Insets.waiting,
            decoration: BoxDecoration(
              color: c.warnTint,
              border: .all(color: c.warnLine),
              borderRadius: Radii.control,
            ),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    S.current.waitingToBeLetIn(
                      vm.waiting.length,
                      vm.waiting.join(', '),
                    ),
                    style: TextStyle(fontSize: FontSizes.lg, color: c.text1),
                  ),
                ),
                TextButton(
                  onPressed: () => onGo(SiteGo.quarantine),
                  child: Text(
                    S.current.review,
                    style: TextStyle(color: c.emberSoft),
                  ),
                ),
              ],
            ),
          ),
        ],
        Gaps.aboveMap,
        Container(
          padding: Insets.map,
          decoration: BoxDecoration(
            color: c.ground0,
            border: .all(color: c.line1),
            borderRadius: Radii.panel,
          ),
          child: Column(
            crossAxisAlignment: .stretch,
            spacing: AppSpacing.map,
            children: [
              const SiteLegend(),
              SiteMap(nodes: _nodes, onTap: onNode),
            ],
          ),
        ),
      ],
    );
    return LayoutBuilder(
      builder: (context, box) {
        final ins = _inspector;
        if (ins == null || box.maxWidth < 1000) {
          return body;
        }
        return Row(
          crossAxisAlignment: .stretch,
          children: [
            Expanded(child: body),
            DetailInspector(
              vm: ins,
              onAction: _act,
              onSubmit: onApprove,
              onSecondary: onReject,
              onUpstream: switch (_output) {
                final o? => (upstream, action) => onOutput(
                  OutputAskAction(o.link, upstream, action),
                ),
                null => null,
              },
              busy: vm.busy,
            ),
          ],
        );
      },
    );
  }
}
