import 'dart:io' show InternetAddress;

import 'package:models/answer_fault.dart';
import 'package:models/found_gateway.dart';

import '../../../wyrm/broker_addresses.dart';
import '../../../wyrm/discovery.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'choose_found_gateway_action.dart';

/// The broker of an address that was typed answered with a certificate this
/// computer does not trust: a site of its own CA (`gateway.tls: "site_ca"`),
/// reached where no search finds it (a VPN, a Mesh, another network). It is
/// checked as one the search found, and its CA goes to the same trust card
/// (ADR 0050 §2.3), so the person compares the code and nothing is trusted
/// before.
///
/// An origin whose CA is pinned already stays refused: there a new CA is no
/// first meeting, and the page does not offer to replace a trust.
class CheckTypedGatewayAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final text = login.gateway;
    bool ofField() => login.gateway == text && !login.choosing;
    if (text == null ||
        !ofField() ||
        !login.noAnswer ||
        login.reason is! AnswerFaultUntrusted) {
      return null;
    }
    for (final g in brokerAddresses(text, login.known)) {
      final uri = g.uri;
      if (uri.scheme != 'https' || discovery.pins.containsKey(g.origin)) {
        continue;
      }
      final address = InternetAddress.tryParse(uri.host) != null;
      final row = await checkFound(
        Announcement(
          name: uri.host,
          hostname: address ? null : uri.host,
          addresses: [if (address) uri.host],
          port: uri.port,
        ),
        reader: deps.gatewayInfo,
        trust: GatewayTrust(discovery.pins),
        now: deps.clock().millisecondsSinceEpoch,
      );
      // the person went on to another broker meanwhile
      if (!ofField()) {
        return null;
      }
      final url = row?.url;
      if (row == null || url == null || row.problem != null || row.known) {
        continue;
      }
      // Its certificate may name another host than the one typed: a pin of
      // that origin is not replaced either.
      if (discovery.pins.containsKey(Uri.parse(url).origin)) {
        continue;
      }
      final standby = login.field.standby ?? '';
      dispatchSync(
        _Typed(
          row.copyWith(
            standby: row.standby ?? (standby.isEmpty ? null : standby),
          ),
        ),
      );
      await dispatchAndWait(ChooseFoundGatewayAction(row.site));
      return null;
    }
    return null;
  }
}

/// [row] takes the place of what a search found of its site: the address
/// typed is the one the person wants.
class _Typed extends Action {
  _Typed(this.row);

  final FoundGateway row;

  @override
  AppState reduce() => state.copyWith.discovery(
    found: discovery.found.add(row.site, row),
  );
}
