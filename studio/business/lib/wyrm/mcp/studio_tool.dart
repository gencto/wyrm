import 'dart:typed_data';

import 'package:async_redux/async_redux.dart';
import 'package:models/mcp_client_info.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';

import '../../dependencies.dart';
import '../../redux/app_state.dart';
import '../../redux/common/action.dart';
import '../decode/mcp_args.dart';
import 'studio_host.dart';

/// One tool of Studio's MCP server (ADR 0079). It knows Studio and nothing
/// of the protocol: [run] is handed a call whose client, session and right
/// to it were checked, and answers with JSON or a picture, or throws a
/// [ToolRefused].
///
/// A new tool: a value of [McpToolId], a class in `tools/`, a line in
/// `studioTools` (`tools/studio_tools.dart`).
abstract class StudioTool {
  const StudioTool();

  McpToolId get id;

  /// What a client shows the person as its name.
  String get title;

  /// What the model is told it does.
  String get description;

  /// The JSON schema of its arguments. A field the schema does not name
  /// is refused before [run].
  Map<String, Object?> input(StudioContract contract);

  /// It changes nothing, on screen or kept.
  bool get readOnly => true;

  /// It removes or replaces something that is not put back by itself.
  bool get destructive => false;

  /// The same call twice does no more than once.
  bool get idempotent => true;

  /// It answers while Studio is locked or logged out.
  bool get whileClosed => false;

  /// It needs the client's switch *May see pages*.
  bool get seesPages => false;

  Future<ToolAnswer> run(ToolCall call);
}

/// How long the answer to one call is waited for. A tool asks [act] right
/// before it changes something: past the time it changes nothing, for the
/// client was told so.
final class McpTurn {
  var _over = false;
  var _acted = false;

  /// Nobody waits for the answer any more.
  bool get over => _over;

  /// Whether the tool may change something now; from then on it did.
  bool act() {
    if (_over) {
      return false;
    }
    return _acted = true;
  }

  /// The time is up. True: the tool had begun to change something.
  bool end() {
    _over = true;
    return _acted;
  }
}

/// Why nobody is there to act for: nobody is logged in, or Studio is
/// locked. Null: the person is there. Asked before a call runs and again
/// before its answer leaves.
ToolRefused? closedNow(AppState state) {
  if (!SelectSession(state).isAvailable) {
    return const ToolRefused(
      McpRefusal.loggedOut,
      'Nobody is logged in to Studio.',
    );
  }
  return SelectDevice(state).locked
      ? const ToolRefused(
          McpRefusal.locked,
          'Studio is locked. The person unlocks it.',
        )
      : null;
}

/// A call as a tool gets it.
final class ToolCall with Selectors {
  const ToolCall({
    required this._store,
    required this.host,
    required this.contract,
    required this.client,
    required this.args,
    required this.turn,
  });

  final Store<AppState> _store;

  /// What only the program with the window can do.
  final StudioHost host;
  final StudioContract contract;

  /// Who asks.
  final McpClientInfo client;
  final McpArgs args;
  final McpTurn turn;

  /// The state as it is now: read it again after an `await`.
  @override
  AppState get state => _store.state;

  @override
  bool isWaiting(Object actionOrTypeOrList, {Object? statusKey}) =>
      _store.isWaiting(actionOrTypeOrList, statusKey: statusKey);

  /// Asked right before the tool changes something, after its last `await`:
  /// the answer is still waited for, the person is there, the client was not
  /// removed.
  bool mayAct() =>
      session.isAvailable &&
      !device.locked &&
      studioMcp.clients.any((c) => c.id == client.id) &&
      turn.act();

  AppDependencies get deps => _store.dependencies! as AppDependencies;

  /// Runs [action]; one that fails refuses the call (the person sees the
  /// failure in Studio, the client only that there was one).
  Future<void> dispatch(Action action) async {
    final status = await _store.dispatchAndWait(action);
    if (!status.isCompletedOk) {
      throw const ToolRefused(McpRefusal.failed, 'Studio could not do it.');
    }
  }
}

/// What a tool answers.
sealed class ToolAnswer {
  const ToolAnswer();
}

/// A JSON object.
final class ToolJson extends ToolAnswer {
  const ToolJson(this.json);

  final Map<String, Object?> json;
}

/// A PNG.
final class ToolPicture extends ToolAnswer {
  const ToolPicture(this.png);

  final Uint8List png;
}

/// A call that is not answered, and why: [text] is for the model, in
/// English, and never holds a text of a document or of the gateway.
final class ToolRefused extends ToolAnswer implements Exception {
  const ToolRefused(this.why, this.text);

  final McpRefusal why;
  final String text;

  @override
  String toString() => 'ToolRefused(${why.wire})';
}
