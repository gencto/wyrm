import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/studio_mcp/actions/add_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/set_studio_mcp_enabled_action.dart';
import 'package:business/redux/studio_mcp/actions/start_studio_mcp_action.dart';
import 'package:business/wyrm/drafts/kept_reads.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:models/json_value.dart';
import 'package:models/view_project_content.dart';
import 'package:models/views_density.dart';
import 'package:models/workspace.dart';
import 'package:storage/storage.dart';

import 'fake_wyrm.dart';

/// The program around Studio's MCP server, in a test: it draws nothing
/// and notes what it was asked.
final class FakeStudioHost implements StudioHost {
  final opened = <StudioPlace>[];
  final inFront = <String, bool>{};
  var pictures = 0;

  /// The texts, the page and what it may read, of the last [picture].
  (ViewProjectContent, String, KeptReads?)? drawn;

  /// Runs inside [picture], before it answers.
  Future<void> Function()? whileDrawing;

  @override
  var dialogOpen = false;

  @override
  var inTray = true;

  @override
  StudioScreen screen = StudioScreen.workspace;

  @override
  Workspace workspace = Workspace.views;

  @override
  List<String> get languages => const ['en', 'uk'];

  @override
  Future<StudioContract> contract() async {
    String text(String name) =>
        File('../../contracts/studio/$name').readAsStringSync();
    final catalog = jsonDecode(text('catalog.json')) as Map<String, Object?>;
    return StudioContract(
      rules: text('rules.md'),
      draftSchema:
          JsonValue.of(jsonDecode(text('draft.schema.json'))) as JsonMap,
      parts: {
        for (final MapEntry(:key, :value)
            in (catalog['parts']! as Map<String, Object?>).entries)
          key: JsonValue.of(value) as JsonMap,
      },
      texts: {'example': text('example.a2ui.jsonl')},
    );
  }

  @override
  Future<void> open(
    StudioPlace place, {
    required bool Function() still,
  }) async {
    opened.add(place);
    await whileOpening?.call();
    mayGoOn = still();
  }

  /// Runs inside [open]; [mayGoOn] is what it was told after that.
  Future<void> Function()? whileOpening;
  bool? mayGoOn;

  @override
  Future<void> keepInFront(String project, {required bool on}) async =>
      inFront[project] = on;

  @override
  Future<Uint8List?> picture(
    ViewProjectContent project,
    String page,
    ViewsDensity density, {
    KeptReads? only,
  }) async {
    pictures++;
    drawn = (project, page, only);
    await whileDrawing?.call();
    return page == 'none' ? null : Uint8List.fromList([137, 80, 78, 71]);
  }
}

/// A running MCP server over a fake Studio, and one client of it.
final class McpDesk {
  McpDesk._(this.store, this.host, this.settings, this.token);

  final Store<AppState> store;
  final FakeStudioHost host;
  final InMemoryKeyValueStorage settings;
  final String token;

  int get port => store.state.studioMcp.port!;

  static Future<McpDesk> open({
    AppState? initial,
    bool loggedIn = true,
    DateTime Function()? clock,
    FakeSession? session,
    InMemoryKeyValueStorage? kept,
  }) async {
    // the tests' own block on sockets
    HttpOverrides.global = null;
    final settings = kept ?? InMemoryKeyValueStorage();
    final host = FakeStudioHost();
    final contract = await host.contract();
    final start = initial ?? AppState.initial();
    final store = fakeStore(
      initial: loggedIn ? start.copyWith.session(token: 'kept') : start,
      settings: settings,
      clock: clock,
      // what the app hands its store (`run_env.dart`)
      viewCatalog: {
        for (final MapEntry(:key, :value) in contract.parts.entries)
          key: value.raw,
      },
    );
    if (session != null) {
      await depsOf(store).attach(session);
    }
    await store.dispatchAndWait(StartStudioMcpAction(host, port: 0));
    await store.dispatchAndWait(SetStudioMcpEnabledAction(on: true));
    final add = AddMcpClientAction('laptop');
    await store.dispatchAndWait(add);
    return McpDesk._(store, host, settings, add.token!);
  }

  /// Puts [change] of the state in its place.
  void put(AppState Function(AppState s) change) =>
      store.dispatchSync(_Put(change));

  Future<void> close() => depsOf(store).studioMcp.dispose();

  /// Sends [body] as it is; the headers default to those of a good client.
  Future<McpReply> send(
    Object? body, {
    String method = 'POST',
    String path = '/mcp',
    String? bearer,
    bool withToken = true,
    String? host,
    Map<String, String> headers = const {},
  }) async {
    final client = HttpClient();
    try {
      final r = await client.open(method, '127.0.0.1', port, path);
      if (withToken) {
        r.headers.set('authorization', 'Bearer ${bearer ?? token}');
      }
      if (host != null) {
        r.headers.set('host', host);
      }
      r.headers
        ..set('accept', 'application/json, text/event-stream')
        ..set('content-type', 'application/json');
      headers.forEach(r.headers.set);
      if (body != null) {
        r.add(
          body is List<int> ? body : utf8.encode(jsonEncode(body)),
        );
      }
      final a = await r.close();
      final text = await utf8.decodeStream(a);
      return McpReply(a.statusCode, text, a.headers);
    } finally {
      client.close(force: true);
    }
  }

  /// A request of the current revision: no session.
  Future<McpReply> ask(
    String method, {
    Map<String, Object?> params = const {},
    String? bearer,
    String? name,
  }) => send(
    {
      'jsonrpc': '2.0',
      'id': 1,
      'method': method,
      'params': {
        ...params,
        '_meta': {
          'io.modelcontextprotocol/protocolVersion': '2026-07-28',
          'io.modelcontextprotocol/clientInfo': {'name': 't', 'version': '1'},
          'io.modelcontextprotocol/clientCapabilities': <String, Object?>{},
        },
      },
    },
    bearer: bearer,
    headers: {
      'mcp-protocol-version': '2026-07-28',
      'mcp-method': method,
      'mcp-name': ?name,
    },
  );

  /// Calls [tool]; the JSON it answered (a refusal is `{error: …}`).
  Future<Map<String, Object?>> call(
    String tool, [
    Map<String, Object?> args = const {},
    String? bearer,
  ]) async {
    final reply = await ask(
      'tools/call',
      params: {'name': tool, 'arguments': args},
      name: tool,
      bearer: bearer,
    );
    return jsonDecode(reply.text1) as Map<String, Object?>;
  }

  /// The code [tool] refuses with, or null.
  Future<String?> refusal(
    String tool, [
    Map<String, Object?> args = const {},
  ]) async => switch (await call(tool, args)) {
    {'error': {'code': final String code}} => code,
    _ => null,
  };
}

final class _Put extends Action {
  _Put(this.change);

  final AppState Function(AppState s) change;

  @override
  AppState reduce() => change(state);
}

final class McpReply {
  const McpReply(this.status, this.body, this.headers);

  final int status;
  final String body;
  final HttpHeaders headers;

  Map<String, Object?> get json => jsonDecode(body) as Map<String, Object?>;

  Map<String, Object?> get result => json['result']! as Map<String, Object?>;

  /// The text of the first content of a tool's answer.
  String get text1 {
    final content = result['content']! as List<Object?>;
    return (content.first! as Map<String, Object?>)['text']! as String;
  }
}
