import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/ca_pin.dart';
import 'package:models/freshness.dart';
import 'package:models/site_answers.dart';

import '../redux/app_state.dart';
import 'freshness.dart';

/// The code of the CA that a connection to [gateway] trusted alone: the
/// SHA-256 of the DER of the CA pinned for its origin (`GatewayTrust`
/// gives a pinned origin that CA and no other root). Null for a gateway
/// without a pin (system roots, plain loopback): the gateway's own word
/// (`/api/info` `ca_fp`) is never taken, since another gateway could claim
/// it (docs/design/specs/offline.md §3).
String? pinnedCaCodeOf(Uri gateway, IMap<String, CaPin> pins) {
  if (gateway.scheme != 'https') {
    return null;
  }
  final pin = pins[gateway.origin];
  if (pin == null) {
    return null;
  }
  try {
    return sha256.convert(base64Decode(pin.ca)).toString();
  } on FormatException {
    return null;
  }
}

/// The id of the answer record of [user] on the gateway whose pinned CA
/// has the code [ca] ([pinnedCaCodeOf]): neither is written as it is.
/// Null without a code: what is kept stays in memory.
String? answerIdOf(String? ca, String user) {
  final code = ca?.trim().toLowerCase() ?? '';
  if (code.isEmpty || user.isEmpty) {
    return null;
  }
  return sha256
      .convert(utf8.encode('wyrm-studio/answers/v1\n$code\n$user'))
      .toString();
}

/// What the screens show of [site] in [s], kept at [at]: its values, the
/// tree, Links and the Sites map. Nothing else of the state: no token, no
/// action's answer, no node's config, no secret. What is stale is dated
/// when it was last live (the cache's own time, the socket lost, the
/// site away), never [at]: kept again, old answers do not turn new, and
/// they still go after 7 days.
SiteAnswers siteAnswersOf(AppState s, String site, DateTime at) {
  final prefix = 'wy/$site/';
  final since = switch (siteFreshnessOf(s, site)) {
    Freshness.live => null,
    Freshness.stale || Freshness.unknown => staleSinceOf(s, site),
  };
  return SiteAnswers(
    site: site,
    savedAt: (since ?? at).toUtc(),
    values: s.live.values.where((k, _) => k.startsWith(prefix)),
    rows: s.nodes.table.where((k, _) => k.startsWith(prefix)),
    order: s.nodes.view.where((k) => k.startsWith(prefix)).toIList(),
    expanded: s.nodes.expanded.where((k) => k.startsWith(prefix)).toISet(),
    links: s.links.table,
    linkOrder: s.links.view,
    directions: s.links.directions,
  );
}

/// [s] with what [a] kept of its site where [s] holds nothing of it yet,
/// marked stale (`site.cachedAt`, `live.restored`) until the site answers
/// (offline.md §2). What [s] holds already is newer and stays.
AppState withAnswers(AppState s, SiteAnswers a) {
  final values = {
    for (final e in a.values.entries)
      if (!s.live.values.containsKey(e.key)) e.key: e.value,
  };
  final tree = s.nodes.table.isEmpty && a.rows.isNotEmpty;
  final links = s.links.table.isEmpty && a.links.isNotEmpty;
  if (values.isEmpty && !tree && !links) {
    return s;
  }
  return s.copyWith(
    site: s.site.copyWith(cachedAt: s.site.cachedAt.add(a.site, a.savedAt)),
    live: s.live.copyWith(
      values: s.live.values.addAll(values.lock),
      restored: s.live.restored.addAll(values.keys),
    ),
    nodes: tree
        ? s.nodes.copyWith(table: a.rows, view: a.order, expanded: a.expanded)
        : s.nodes,
    links: links
        ? s.links.copyWith(
            table: a.links,
            view: a.linkOrder,
            directions: a.directions,
          )
        : s.links,
  );
}
