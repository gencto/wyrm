import 'package:models/plain_value.dart';

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/plain_value.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'retrieve_peers_action.dart';

/// `sys/upstream` ▸ `add {name, url, ca, token?, enabled?, allow_config?}`
/// (config): this broker dials out to the upstream and asks it to authorize
/// it there (ADR 0015).
class AddUpstreamAction extends Action {
  AddUpstreamAction(this.args);

  @override
  Action again() => AddUpstreamAction(args);

  @override
  Action reload() => RetrievePeersAction();

  final Map<String, Object?> args;

  @override
  Future<AppState?> reduce() async {
    // The table is read again, also after a refusal: it shows what is.
    // It changes no state itself: what it did shows in the table read.
    try {
      await _run();
    } finally {
      await dispatchAndWait(RetrievePeersAction());
    }
    return null;
  }

  Future<void> _run() async {
    final rows = await invokeAll(
      deps.wyrm,
      '${site.root}/sys/upstream',
      'add',
      valueOf({
        for (final e in args.entries)
          if (e.value != null && e.value != '') e.key: e.value,
      }),
    );
    for (final r in rows) {
      requireSuccess(
        r,
        '${site.root}/sys/upstream',
        'add',
        thing: switch (plainValueOf(args['name'])) {
          PlainValueText(:final text) => text,
          _ => null,
        },
      );
    }
    return;
  }
}
