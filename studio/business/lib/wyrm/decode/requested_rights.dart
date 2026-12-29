import 'package:models/requested_right.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'decoded.dart';

const _shape = 'package manifest';

/// The mark of a UDP entry of `net` (ADR 0086).
const _udp = 'udp:';

/// The rights a package's manifest asks for (`wyrm-link.json` as plain
/// JSON): its [capabilities] (`net`, `serial`, `store_mb`, `memory_mb`,
/// `call_ms`) and its [requester] grants (`{path, level}`). A field of another type
/// is [Invalid] with its name.
Decoded<List<RequestedRight>> requestedRightsOf(
  Object? capabilities,
  Object? requester,
) {
  final rights = <RequestedRight>[];
  switch (capabilities) {
    case null:
      break;
    case final Map<String, Object?> c:
      switch (c['net']) {
        case null:
          break;
        case final List<Object?> n when n.every((e) => e is String):
          final hosts = [
            for (final e in n.cast<String>())
              if (!e.startsWith(_udp)) e,
          ];
          final places = [
            for (final e in n.cast<String>())
              if (e.startsWith(_udp)) e.substring(_udp.length),
          ];
          if (hosts.isNotEmpty) {
            rights.add(RequestedRight.network(hosts));
          }
          if (places.isNotEmpty) {
            rights.add(RequestedRight.datagrams(places));
          }
        default:
          return const Invalid(
            _shape,
            'capabilities.net',
            'not a list of texts',
          );
      }
      for (final MapEntry(key: field, value: right)
          in <String, RequestedRight Function(int)>{
            'serial': RequestedRight.serial,
            'store_mb': RequestedRight.store,
            'memory_mb': RequestedRight.memory,
            'call_ms': RequestedRight.call,
          }.entries) {
        switch (c[field]) {
          case null:
            break;
          case 0 when field == 'serial':
            break;
          case final int n:
            rights.add(right(n));
          default:
            return Invalid(_shape, 'capabilities.$field', 'not a whole number');
        }
      }
    default:
      return const Invalid(_shape, 'capabilities', 'not a map');
  }
  switch (requester) {
    case null:
      break;
    case final List<Object?> grants:
      for (final g in grants) {
        if (g case {'path': final String path, 'level': final String level}) {
          final perm = Perm.fromWire(level);
          if (perm == null) {
            return const Invalid(_shape, 'requester.level', 'not a level');
          }
          rights.add(RequestedRight.grant(level: perm, path: path));
        } else {
          return const Invalid(_shape, 'requester', 'not a {path, level}');
        }
      }
    default:
      return const Invalid(_shape, 'requester', 'not a list');
  }
  return Valid(rights);
}
