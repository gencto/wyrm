import 'package:ui/charts/site_map.dart';
import 'package:ui/containers/catalog_words.dart';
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

/// Sites with [picked] (the output `pg-history` unless given).
SitesPage sitesOutputs({SiteRef picked = const SiteRef(.output, 'pg')}) =>
    SitesPage(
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
            ref: const SiteRef(SiteNodeKind.output, 'uplink/mqtt-cloud'),
            name: 'mqtt-cloud',
            parent: _self,
            selected: picked.name == 'uplink/mqtt-cloud',
            output: const SiteOutputData(
              title: 'Platform upstreams',
              link: 'uplink',
              target: 'mqtt-cloud',
              builtIn: true,
              category: CatalogCategoryKnownVm(LinkCategoryTag.platforms),
              status: 'waiting',
              error: 'connection refused',
              backlog: 3,
            ),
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
        detail: const OutputSiteVm(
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
    );
