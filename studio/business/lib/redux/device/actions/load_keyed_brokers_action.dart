import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/device_keys.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Which of the person's own brokers this computer holds a device key for,
/// so the list says it beside them: the origins of their main gateways into
/// `device.keyed`. None where the computer cannot ask for a finger or a
/// face now.
class LoadKeyedBrokersAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final keys = await deps.deviceKey.isAvailable();
    final keyed = <String>{};
    if (keys.available) {
      for (final broker in login.recent) {
        final account = accountOf(broker, login.user);
        if (account == null) {
          continue;
        }
        final record = await deps.deviceRecords.read(
          account.origin,
          account.user,
        );
        if (record.usable) {
          keyed.add(account.origin);
        }
      }
    }
    return state.copyWith.device(
      available: keys.available,
      kind: keyKindOf(keys.kind),
      keyed: keyed.lock,
    );
  }
}
