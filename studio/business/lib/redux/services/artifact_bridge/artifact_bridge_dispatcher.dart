import 'package:async_redux/async_redux.dart';
import 'package:models/studio_error.dart';
import 'package:models/view_action_kind.dart';
import 'package:wyrm_client/wyrm_client.dart' show Status, WyrmException;

import '../../../dependencies.dart';
import '../../../wyrm/artifacts/artifact_host.dart';
import '../../../wyrm/decode/artifact_wire.dart';
import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../views/actions/run_view_action.dart';
import 'artifact_bridge.dart';

/// What an artifact's host asks of the app, answered from the store: a
/// write is the same [RunViewAction] a part of a view runs.
class ArtifactBridgeDispatcher implements ArtifactBridgeServiceListener {
  ArtifactBridgeDispatcher({required this._store});

  final Store<AppState> _store;

  AppDependencies get _deps => _store.dependencies! as AppDependencies;

  @override
  Future<String> site() async {
    final session = _deps.session;
    if (session == null) {
      throw WyrmException.of(Status.disconnected, 'no session');
    }
    return (await session.identity()).site;
  }

  @override
  bool get projectWrites => !_store.state.views.readOnly;

  @override
  Future<bool> siteWrites() => _deps.artifactWrites();

  @override
  Future<ArtifactWritten> run(ArtifactWrite write) async {
    final action = switch (write) {
      ArtifactSet(:final key, :final value) => RunViewAction(
        ViewActionKind.set.wire,
        {'key': key, 'value': value},
      ),
      ArtifactInvoke(:final key, :final action, :final args) => RunViewAction(
        ViewActionKind.invoke.wire,
        {'key': key, 'action': action, 'args': args},
      ),
    };
    final status = await _store.dispatchAndWait(action);
    if (status.isDispatchAborted) {
      return const .refused(.busy);
    }
    return switch (status.originalError) {
      null => .done(action.answer),
      StudioException(:final error) => .refused(_refusal(error)),
      _ => const .refused(.failed),
    };
  }

  static ArtifactError _refusal(StudioError e) => switch (e.kind) {
    .rights => .denied,
    .busy => .busy,
    .input => .badRequest,
    .gone => .notFound,
    _ => .failed,
  };
}
