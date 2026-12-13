import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/config_closed.dart';
import 'package:models/install_target.dart';
import 'package:models/link_install_call.dart';
import 'package:models/site_relation.dart';
import 'package:wyrm_client/wyrm_client.dart' show NodeMeta, Perm, SiteSection;

import '../../../wyrm/calls.dart';
import '../../../wyrm/catalog.dart';
import '../../../wyrm/decode/broker_text.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Reads what Add a link offers on the site on screen: the drivers the
/// broker hosts (`sys/links` ▸ `install` `driver` choices) and the packages
/// its repository has for its host (`install_repo` `package` choices),
/// described by the rows of `attr.catalog` where the broker has them; the
/// brokers a link can go to (this one and the sites below it, each with
/// the broker on the way that does not take config from above, if any;
/// which ones the user may install on is `installTargetReason`, read from
/// the grants when drawn). As Add output (ADR 0056) the drivers and
/// packages are the choices of `sys/upstream` ▸ `add_output`, described by
/// the same rows.
class RetrieveInstallCatalogAction extends Action {
  @override
  Action again() => RetrieveInstallCatalogAction();

  @override
  Future<AppState?> reduce() async {
    final root = site.root;
    final viewed = site.viewed;
    if (root == null || viewed == null) {
      return null;
    }
    final api = deps.wyrm;
    final output = linkInstall.output;
    final (meta, version, upstream) = await (
      metaOf(api, '$root/sys/links'),
      readValue(api, '$root/sys/version'),
      // Add output (ADR 0056): what `add_output` offers is the list
      output ? metaOf(api, '$root/sys/upstream') : Future<NodeMeta?>.value(),
    ).wait;
    if (linkInstall.output != output) {
      // Add a link was opened again the other way while this read ran
      return null;
    }
    final from = output ? upstream : meta;
    List<String> choices(LinkInstallCall action, String param) =>
        from?.actions?[action.wire]?.params[param]?.enumValues ?? const [];
    final install = output
        ? LinkInstallCall.addOutput
        : LinkInstallCall.builtIn;
    final repo = output
        ? LinkInstallCall.addOutput
        : LinkInstallCall.repository;
    final counts = <String, int>{};
    for (final l in links.table.values) {
      counts[l.driver] = (counts[l.driver] ?? 0) + 1;
    }
    final catalog = catalogOf(
      drivers: choices(install, 'driver'),
      packages: choices(repo, 'package'),
      existing: counts,
      brokerVersion: brokerTextOf(
        version,
        'sys',
        'version',
      ).orWarn('sys/version of $viewed'),
      // ADR 0043 §7: titles, versions and the official mark from the
      // broker; an older broker sends none.
      rows: catalogRowsOf(meta.attr),
    );
    final sites = [
      viewed,
      for (final c in site.choices)
        if (c.relation == SiteRelation.downstream && c.site != viewed) c.site,
    ];
    // ADR 0018: a broker below takes a config call from above only while
    // its `sys/upstream/<the one above>/allow_config` is on; else its
    // router drops the call and the install ends as `timeout: no reply`.
    // Each hop on the way from the home site is read once.
    // Read only by a user who reads `sys`: one who does not may not
    // install anyway (`installTargetReason`), and the read would only wait.
    final parents = {
      if (site.reaches(SiteSection.sys, Perm.read))
        for (final c in site.choices) c.site: ?c.parent,
    };
    final open = <String, Future<bool?>>{};
    Future<ConfigClosed?> closedOn(String target) async {
      final seen = <String>{};
      for (var at = target; seen.add(at);) {
        final up = parents[at];
        if (up == null) {
          return null;
        }
        final allows = await (open[at] ??=
            readValue(api, 'wy/$at/sys/upstream/$up/allow_config').then(
              (v) => brokerBoolOf(
                v,
                'sys/upstream',
                'allow_config',
              ).orWarn('sys/upstream/$up/allow_config of $at'),
            ));
        if (allows == false) {
          return ConfigClosed(site: at, upstream: up);
        }
        at = up;
      }
      return null;
    }

    final targets = await Future.wait([
      for (final s in sites)
        (readValue(api, 'wy/$s/sys/distribution'), closedOn(s)).wait.then(
          (r) => InstallTarget(
            site: s,
            host: hostOf(
              brokerTextOf(
                r.$1,
                'sys',
                'distribution',
              ).orWarn('sys/distribution of $s'),
            ),
            closed: r.$2,
          ),
        ),
    ]);
    return state.copyWith.linkInstall(
      catalog: catalog,
      targets: targets.lock,
      broker: linkInstall.broker ?? viewed,
    );
  }
}
