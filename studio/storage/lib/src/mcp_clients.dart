import 'dart:convert';

import 'base_key_value_storage.dart';

/// A client of Studio's MCP server (ADR 0079) as it is stored: its token
/// is not kept, only the token's SHA-256.
final class KeptMcpClient {
  const KeptMcpClient({
    required this.id,
    required this.name,
    required this.tokenSha256,
    required this.addedUs,
    this.lastUsedUs,
    this.maySee = false,
  });

  /// Of the form Studio makes ([_idForm]): it names the client's key file.
  final String id;
  final String name;

  /// SHA-256 of the token, hex.
  final String tokenSha256;

  /// Microseconds since the Unix epoch.
  final int addedUs;
  final int? lastUsedUs;

  /// It may take pictures of pages.
  final bool maySee;

  KeptMcpClient copyWith({int? lastUsedUs, bool? maySee}) => KeptMcpClient(
    id: id,
    name: name,
    tokenSha256: tokenSha256,
    addedUs: addedUs,
    lastUsedUs: lastUsedUs ?? this.lastUsedUs,
    maySee: maySee ?? this.maySee,
  );

  Map<String, Object?> _toMap() => {
    'id': id,
    'name': name,
    'token': tokenSha256,
    'added': addedUs,
    'used': ?lastUsedUs,
    'see': maySee,
  };

  /// Nine random bytes in base64url.
  static final _idForm = RegExp(r'^[A-Za-z0-9_-]{12}$');

  static KeptMcpClient? _of(Object? v) => switch (v) {
    {
      'id': final String id,
      'name': final String name,
      'token': final String token,
      'added': final int added,
    }
        when _idForm.hasMatch(id) =>
      KeptMcpClient(
        id: id,
        name: name,
        tokenSha256: token,
        addedUs: added,
        lastUsedUs: switch (v['used']) {
          final int t => t,
          _ => null,
        },
        maySee: v['see'] == true,
      ),
    _ => null,
  };
}

/// The clients of Studio's MCP server, under one key: a JSON list of
/// [KeptMcpClient]. One that does not read is dropped.
final class McpClients {
  const McpClients(this._storage);

  static const key = 'mcpClients';

  final BaseKeyValueStorage _storage;

  Future<List<KeptMcpClient>> read() async {
    final text = await _storage.get<String>(key);
    if (text == null) {
      return const [];
    }
    try {
      return [
        for (final v in jsonDecode(text) as List<Object?>)
          ?KeptMcpClient._of(v),
      ];
    } on Object {
      return const [];
    }
  }

  Future<void> write(Iterable<KeptMcpClient> all) => all.isEmpty
      ? _storage.delete(key)
      : _storage.put(key, jsonEncode([for (final c in all) c._toMap()]));
}
