import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:crypto/crypto.dart';
import 'package:models/json_value.dart';
import 'package:models/mcp_client_info.dart';
import 'package:models/mcp_refusal.dart';
import 'package:storage/storage.dart';

import '../../../common/services/interface.dart';
import '../../../wyrm/mcp/client_proof.dart';
import '../../../wyrm/mcp/mcp_keys.dart';
import '../../../wyrm/mcp/studio_host.dart';
import '../../../wyrm/mcp/studio_mcp.dart';
import '../../../wyrm/mcp/studio_tool.dart';

/// What the server tells and asks its keeper.
abstract interface class StudioMcpServiceListener {
  /// The server's state changed: its [port] (null: it does not listen),
  /// whether that is not the usual one, whether no port could be opened.
  void onServer({required bool moved, required bool fault, int? port});

  /// The clients, the first one added first.
  void onClients(List<McpClientInfo> clients);

  /// Runs [tool] for [client] on Studio, or refuses it; it changes nothing
  /// once [turn] is over.
  Future<ToolAnswer> onCall(
    McpClientInfo client,
    StudioTool tool,
    JsonMap args,
    McpTurn turn,
  );
}

/// Studio's MCP server and its clients (ADR 0079): it listens while the
/// setting is on, knows each client by the hash of its token, and hands a
/// call of a tool to its listener. It is there only where the program
/// around it gave a [StudioHost]: a desktop.
class StudioMcpService extends DisposableServiceInterface
    implements StudioMcpBackend {
  StudioMcpService({
    required this._listener,
    required this._kept,
    required this._keys,
    required this.tools,
    this.clock = DateTime.now,
  });

  final StudioMcpServiceListener _listener;
  final McpClients _kept;
  final McpKeys _keys;
  final DateTime Function() clock;

  int _port = StudioMcp.usualPort;

  @override
  final List<StudioTool> tools;

  /// The most clients at once.
  static const maxClients = 8;

  /// How often at most a client's last use is written to the disk.
  static const saveUse = Duration(minutes: 1);

  /// How long a tool may take; past it the call is refused and the
  /// client's place is free again.
  var patience = const Duration(seconds: 60);

  StudioHost? _host;
  StudioContract? _contract;
  List<KeptMcpClient> _clients = const [];
  final _savedUse = <String, int>{};

  /// The name on the wire → the client's id. Who asks for a proof has shown
  /// nothing: only a name that is here reads a key file, and one of them.
  final _names = <String, String>{};
  StudioMcp? _server;
  Future<void> _turn = Future.value();

  /// The program around Studio; null: this Studio has no server.
  StudioHost? get host => _host;

  @override
  StudioContract get contract =>
      _contract ?? (throw StateError('no StudioHost'));

  /// Reads the clients and gets ready to listen for [host], at [port]
  /// when it is free (0: any free one).
  Future<void> attach(StudioHost host, {int port = StudioMcp.usualPort}) =>
      _next(() async {
        _port = port;
        _contract = await host.contract();
        _host = host;
        _clients = await _kept.read();
        _names.clear();
        for (final c in _clients) {
          if (_keys.read(c.id) case final key?) {
            _names[ClientProof.nameOf(key)] = c.id;
          }
        }
        _tellClients();
      });

  /// Listens ([on]) or stops. A port that is taken gives way to any free
  /// one, which the dialog shows.
  Future<void> setOn({required bool on}) => _next(() async {
    if (!on || _host == null) {
      final server = _server;
      _server = null;
      await server?.stop();
      _listener.onServer(moved: false, fault: false);
      return;
    }
    if (_server != null) {
      return;
    }
    final server = StudioMcp(this);
    for (final p in {_port, 0}) {
      try {
        final at = await server.start(port: p);
        _server = server;
        _listener.onServer(
          port: at,
          moved: _port != 0 && at != _port,
          fault: false,
        );
        return;
      } on SocketException catch (e) {
        logger.warning('port $p: ${e.osError?.message}');
      }
    }
    _listener.onServer(moved: false, fault: true);
  });

  /// Adds a client named [name] and answers its token: 256 random bits,
  /// which are here for the only time. Null: there are [maxClients].
  Future<String?> add(String name) async {
    String? token;
    await _next(() async {
      if (_clients.length >= maxClients) {
        return;
      }
      final random = Random.secure();
      List<int> bits(int n) => [
        for (var i = 0; i < n; i++) random.nextInt(256),
      ];
      final secret = base64Url.encode(bits(32)).replaceAll('=', '');
      final id = base64Url.encode(bits(9));
      // first: a client whose key cannot be kept private is not made
      final key = ClientProof.keyOf(secret);
      _keys.write(id, key);
      _names[ClientProof.nameOf(key)] = id;
      await _put([
        ..._clients,
        KeptMcpClient(
          id: id,
          name: name,
          tokenSha256: sha256.convert(utf8.encode(secret)).toString(),
          addedUs: clock().toUtc().microsecondsSinceEpoch,
        ),
      ]);
      token = secret;
    });
    return token;
  }

  /// Removes the client [id]: its token is good for nothing from now, its
  /// sessions end.
  Future<void> remove(String id) => _next(() async {
    // out of memory first: a slow disk must not keep the token good
    final left = [
      for (final c in _clients)
        if (c.id != id) c,
    ];
    _clients = left;
    _savedUse.remove(id);
    _names.removeWhere((_, of) => of == id);
    await _server?.end(id);
    await _put(left);
    _keys.delete(id);
  });

  /// Gives the client [id] the pictures of pages, or takes them back.
  Future<void> setMaySee(String id, {required bool on}) => _next(
    () => _put([
      for (final c in _clients)
        if (c.id == id) c.copyWith(maySee: on) else c,
    ]),
  );

  @override
  String? clientOf(List<int> tokenHash) {
    String? found;
    // every client is compared, each to its end: how long it takes says
    // nothing of a token
    final got = Digest(tokenHash).toString();
    for (final c in _clients) {
      if (ClientProof.same(got, c.tokenSha256)) {
        found = c.id;
      }
    }
    if (found != null) {
      _used(found);
    }
    return found;
  }

  @override
  McpSigner? signerOf(String name) {
    final id = _names[name];
    // read each time: a file that others may read now is no key any more
    final key = id == null ? null : _keys.read(id);
    return id != null && key != null && ClientProof.nameOf(key) == name
        ? McpSigner(id, key)
        : null;
  }

  @override
  bool signed(String client) {
    final there = _clients.any((c) => c.id == client);
    if (there) {
      _used(client);
    }
    return there;
  }

  @override
  Future<ToolAnswer?> call(String client, String tool, JsonMap args) async {
    final it = tools.where((t) => t.id.wire == tool).firstOrNull;
    if (it == null) {
      return null;
    }
    const removed = ToolRefused(
      McpRefusal.notAllowed,
      'The person removed this client.',
    );
    final who = _infoOf(client);
    if (who == null) {
      return removed;
    }
    final turn = McpTurn();
    final answer = await _listener
        .onCall(who, it, args, turn)
        .timeout(
          patience,
          onTimeout: () => ToolRefused(
            McpRefusal.failed,
            turn.end()
                ? 'Studio began it and did not end in time. Look what '
                      'changed before you ask again.'
                : 'Studio did not answer in time and changed nothing.',
          ),
        );
    // removed while it ran: it gets nothing any more
    return _infoOf(client) == null ? removed : answer;
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    await setOn(on: false);
  }

  /// [client] sent a request: the dialog says so, the disk at most once
  /// in [saveUse].
  void _used(String client) {
    final now = clock().toUtc().microsecondsSinceEpoch;
    _clients = [
      for (final c in _clients)
        if (c.id == client) c.copyWith(lastUsedUs: now) else c,
    ];
    _tellClients();
    final saved = _savedUse[client];
    if (saved == null || now - saved >= saveUse.inMicroseconds) {
      _savedUse[client] = now;
      _next(() => _kept.write(_clients)).ignore();
    }
  }

  McpClientInfo? _infoOf(String id) =>
      switch (_clients.where((c) => c.id == id).firstOrNull) {
        final c? => _info(c),
        null => null,
      };

  static McpClientInfo _info(KeptMcpClient c) => McpClientInfo(
    id: c.id,
    name: c.name,
    added: _utc(c.addedUs),
    lastUsed: switch (c.lastUsedUs) {
      final t? => _utc(t),
      null => null,
    },
    maySee: c.maySee,
  );

  static DateTime _utc(int us) =>
      DateTime.fromMicrosecondsSinceEpoch(us, isUtc: true);

  Future<void> _put(List<KeptMcpClient> clients) async {
    _clients = clients;
    _tellClients();
    await _kept.write(clients);
  }

  void _tellClients() => _listener.onClients([
    for (final c in _clients) _info(c),
  ]);

  /// One change at a time, in the order they were asked for.
  Future<void> _next(Future<void> Function() change) {
    final run = _turn.then((_) => change());
    _turn = run.catchError((Object _) {});
    return run;
  }
}
