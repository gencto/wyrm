import 'package:models/json_value.dart';
import 'package:models/studio_call.dart';
import 'package:models/studio_call_op.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show AgentTaskRecord, DecodeError, Value;

import '../mappers/values.dart' show toDart;
import 'decoded.dart';

/// The call [id] of a task's record; [Valid] with null when the record has
/// none. Its input came from the model: it is JSON here and no more, each
/// tool reads its own fields.
Decoded<StudioCall?> studioCallOf(Value record, int id) {
  try {
    final calls = AgentTaskRecord.fromValue(record).studioCalls;
    final call = calls.where((c) => c.id == id).firstOrNull;
    if (call == null) {
      return const Valid(null);
    }
    final args = JsonValue.tryOf(
      toDart(call.args) ?? const <String, Object?>{},
    );
    if (args is! JsonMap) {
      return const Invalid('studio call', 'args', 'not a map');
    }
    return Valid(
      StudioCall(
        id: call.id,
        op: StudioCallOp.fromWire(call.op),
        args: args,
        bytes: call.bytes,
        done: call.done,
      ),
    );
  } on DecodeError catch (e) {
    return Invalid(
      'studio call',
      e.path,
      'expected ${e.expected}, got ${e.got}',
    );
  }
}
