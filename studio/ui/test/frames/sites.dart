import 'package:ui/charts/site_map.dart';
import 'package:ui/containers/catalog_words.dart';
import 'package:ui/containers/upstream_card.dart';
import 'package:ui/indicators/level_badge.dart';
import 'package:ui/models/disabled.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/pages/link_install_data.dart';
import 'package:ui/pages/links_data.dart';
import 'package:ui/pages/sites_page.dart';

// The data of board *Studio · Sites* with the outputs of ADR 0056: the
// broker above and the ways the site's data leaves it in the top row, this
// broker in the middle, the broker below and a device link at the bottom.

void _none(Object? _) {}

void _nothing() {}

const _self = SiteRef(SiteNodeKind.self, 'plant');

const _pg = SiteOutputData(
  title: 'PostgreSQL / TimescaleDB',
  link: 'pg-history',
  category: CatalogCategoryKnownVm(LinkCategoryTag.historySync),
  linkState: LinkStateWord.connected,
  status: 'connected',
  backlog: 120,
);

/// A platform link (ADR 0074) on the map: an ordinary output.
const _mqttCard = SiteOutputData(
  title: 'MQTT (UNS)',
  link: 'mqtt-cloud',
  category: CatalogCategoryKnownVm(LinkCategoryTag.platforms),
  linkState: LinkStateWord.connected,
  readsByGrant: true,
  status: 'waiting',
  error: 'connection refused',
  backlog: 3,
);

/// The platform link picked: what its tree and its grants say; [link] and
/// [title] for a link of another name (an empty title: named by its link).
SiteOutputData mqttPicked({
  bool granted = true,
  bool commands = false,
  List<UpstreamCardVm>? upstreams,
  String link = 'mqtt-cloud',
  String? title,
}) => SiteOutputData(
  title: title ?? (commands ? 'Home Assistant' : 'MQTT (UNS)'),
  link: link,
  category: const CatalogCategoryKnownVm(LinkCategoryTag.platforms),
  linkState: LinkStateWord.connected,
  readsByGrant: true,
  commandsByGrant: commands,
  readsNothing: !granted,
  status: 'waiting',
  error: 'connection refused',
  backlog: 3,
  grants: [
    if (granted) const GrantRightVm(AccessLevel.read, 'wy/{site}/downstream'),
  ],
  tree: OutputTreeVm(
    add: NodeActionVm(
      name: 'add_upstream',
      label: commands ? 'Add Home Assistant upstream' : 'Add MQTT upstream',
    ),
    upstreams: upstreams ?? _upstreams,
  ),
);

const _actions = [
  NodeActionVm(name: 'edit', label: 'Edit'),
  NodeActionVm(name: 'set_password', label: 'Set password'),
  NodeActionVm(name: 'test_connection', label: 'Test connection'),
  NodeActionVm(name: 'remove', label: 'Remove'),
];

/// An upstream whose actions the user may not run.
const lockedUpstreams = [
  UpstreamCardVm(
    name: 'home',
    status: 'connected',
    tone: Tone.good,
    actions: [
      NodeActionVm(
        name: 'remove',
        label: 'Remove',
        disabled: NeedsLevel(AccessLevel.config, 'downstream/mqtt-cloud/home'),
      ),
    ],
  ),
];

const _upstreams = [
  UpstreamCardVm(
    name: 'factory-cloud-broker-eu-west-1-primary-production-uns',
    status: 'connected',
    tone: Tone.good,
    actions: _actions,
  ),
  UpstreamCardVm(
    name: 'backup',
    status: 'failed',
    tone: Tone.bad,
    error:
        'not authorized: the broker refused the user name or the password '
        '(CONNACK 5); nothing is tried again until Edit or Set password',
    actions: _actions,
  ),
];

/// Sites with [picked] (the output `pg-history` unless given); [output]
/// is what the inspector of the platform link shows when it is picked.
SitesPage sitesOutputs({
  SiteRef picked = const SiteRef(.output, 'pg'),
  SiteOutputData? output,
}) => sitesPage(picked: picked, output: output ?? mqttPicked());

/// Sites with [picked]; the platform link is [output], on the map under
/// its own link id.
SitesPage sitesPage({
  required SiteRef picked,
  required SiteOutputData output,
}) => SitesPage(
  vm: SitesVm(
    site: 'plant',
    outputs: true,
    nodes: [
      const SiteNodeData(
        ref: SiteRef(SiteNodeKind.upstream, 'central'),
        name: 'central',
        connected: true,
      ),
      SiteNodeData(
        ref: SiteRef(SiteNodeKind.output, output.link),
        name: output.link,
        parent: _self,
        selected: picked.name == output.link,
        output: picked.name == output.link ? output : _mqttCard,
      ),
      SiteNodeData(
        ref: const SiteRef(SiteNodeKind.output, 'pg'),
        name: 'pg-history',
        parent: _self,
        selected: picked.name == 'pg',
        output: _pg,
      ),
      const SiteNodeData(
        ref: _self,
        name: 'plant',
        parent: SiteRef(SiteNodeKind.upstream, 'central'),
      ),
      const SiteNodeData(
        ref: SiteRef(SiteNodeKind.downstream, 'line1'),
        name: 'line1',
        parent: _self,
      ),
      const SiteNodeData(
        ref: SiteRef(SiteNodeKind.device, 'field-gw'),
        name: 'field-gw',
        detail: '10.0.0.7:7447',
        parent: _self,
        connected: true,
      ),
    ],
    detail: picked.name == output.link
        ? OutputSiteVm(
            output.name,
            'wy/plant/downstream/${output.link}',
            output: output,
          )
        : const OutputSiteVm(
            'pg-history',
            'wy/plant/downstream/pg-history',
            output: _pg,
          ),
  ),
  onNode: _none,
  onConnect: _nothing,
  onToken: _nothing,
  onGo: _none,
  onDeauthorize: _nothing,
  onApprove: (_) => null,
  onReject: _nothing,
  onOutput: _none,
);

/// Sites shown while plant's answers are stale (docs/design/specs/offline.md
/// §2): every broker and link drawn as not reached, the outputs' link
/// states unknown; the shell's banner tells why and since when.
SitesPage sitesStale() => SitesPage(
  vm: SitesVm(
    site: 'plant',
    outputs: true,
    nodes: [
      const SiteNodeData(
        ref: SiteRef(SiteNodeKind.upstream, 'central'),
        name: 'central',
        offline: true,
      ),
      SiteNodeData(
        ref: const SiteRef(SiteNodeKind.output, 'mqtt-cloud'),
        name: 'mqtt-cloud',
        parent: _self,
        offline: true,
        output: _stale(_mqttCard),
      ),
      SiteNodeData(
        ref: const SiteRef(SiteNodeKind.output, 'pg'),
        name: 'pg-history',
        parent: _self,
        selected: true,
        offline: true,
        output: _stale(_pg),
      ),
      const SiteNodeData(
        ref: _self,
        name: 'plant',
        parent: SiteRef(SiteNodeKind.upstream, 'central'),
        offline: true,
      ),
      const SiteNodeData(
        ref: SiteRef(SiteNodeKind.downstream, 'line1'),
        name: 'line1',
        parent: _self,
        offline: true,
      ),
      const SiteNodeData(
        ref: SiteRef(SiteNodeKind.device, 'field-gw'),
        name: 'field-gw',
        detail: '10.0.0.7:7447',
        parent: _self,
        offline: true,
      ),
    ],
    detail: OutputSiteVm(
      'pg-history',
      'wy/plant/downstream/pg-history',
      output: _stale(_pg),
    ),
  ),
  onNode: _none,
  onConnect: _nothing,
  onToken: _nothing,
  onGo: _none,
  onDeauthorize: _nothing,
  onApprove: (_) => null,
  onReject: _nothing,
  onOutput: _none,
);

/// [o] as the cache or a site that does not answer shows it: no word of
/// its state now, its counts kept.
SiteOutputData _stale(SiteOutputData o) => SiteOutputData(
  title: o.title,
  link: o.link,
  category: o.category,
  linkState: LinkStateWord.unknown,
  readsByGrant: o.readsByGrant,
  backlog: o.backlog,
);
