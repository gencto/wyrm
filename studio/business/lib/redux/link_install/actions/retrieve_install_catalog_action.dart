import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/install_target.dart';
import 'package:models/link_install_call.dart';
import 'package:models/site_relation.dart';
import 'package:wyrm_client/wyrm_client.dart' show NodeMeta;

import '../../../wyrm/calls.dart';
import '../../../wyrm/catalog.dart';
import '../../../wyrm/decode/broker_text.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Reads what Add a link offers on the site on screen: the drivers the
/// broker hosts (`sys/links` ▸ `install` `driver` choices) and the packages
/// its repository has for its host (`install_repo` `package` choices),
/// described by the rows of `attr.catalog` where the broker has them; the
/// brokers a link can go to (this one and the sites below it; which ones
/// the user may install on is `installTargetReason`, read from the grants
/// when drawn). As Add output (ADR 0056) the drivers and packages are the
/// choices of `sys/upstream` ▸ `add_output`, described by the same rows.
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
    final targets = await Future.wait([
      for (final s in sites)
        readValue(api, 'wy/$s/sys/distribution').then(
          (d) => InstallTarget(
            site: s,
            host: hostOf(
              brokerTextOf(
                d,
                'sys',
                'distribution',
              ).orWarn('sys/distribution of $s'),
            ),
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
