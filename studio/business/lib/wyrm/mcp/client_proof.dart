import 'dart:convert';

import 'package:crypto/crypto.dart';

/// How `wyrm-mcp --studio` and Studio know each other without the token
/// going over the wire (ADR 0079 §2a). A port on loopback can be taken by
/// another program while Studio is closed, so Studio proves itself first
/// and every request is signed.
///
/// [key] is made of the client's token by [keyOf]; both sides have it. The
/// port is part of what is signed: a program on Studio's usual port cannot
/// pass a proof on from Studio on another one. The same texts are in
/// `tools/wyrm-mcp/src/studio/proof.rs`; one vector is tested in both.
final class ClientProof {
  const ClientProof(this.key, this.port);

  final List<int> key;

  /// The bytes of a key.
  static const keyBytes = 32;

  /// The key of a client with [token]. It does not follow from the
  /// SHA-256 of the token, which the settings keep.
  static List<int> keyOf(String token) => _hmac(utf8.encode(token), 'key');

  /// The port Studio listens on.
  final int port;

  static const _lead = 'wyrm-studio/1';

  /// 256 bits in hex: a nonce, a MAC.
  static final _bits = RegExp(r'^[0-9a-f]{64}$');

  static bool isNonce(String text) => _bits.hasMatch(text);

  /// The name of the client on the wire; it says nothing of the key.
  static String nameOf(List<int> key) => _mac(key, 'id').substring(0, 32);

  /// That Studio knows the key: its answer to the client's [nonce].
  String ofStudio(String nonce) => _mac(key, 'studio\n$port\n$nonce');

  /// That the client knows it: over one request and its [body].
  String ofRequest(SignedRequest r, List<int> body) => _mac(
    key,
    'client\n$port\n${r.at}\n${r.nonce}\n${sha256.convert(body)}',
  );

  static String _mac(List<int> key, String text) =>
      '${Digest(_hmac(key, text))}';

  static List<int> _hmac(List<int> key, String text) =>
      Hmac(sha256, key).convert(utf8.encode('$_lead $text')).bytes;

  /// Whether [a] and [b] are the same; the time it takes says nothing.
  static bool same(String a, String b) {
    var differs = a.length ^ b.length;
    for (var i = 0; i < a.length; i++) {
      differs |= a.codeUnitAt(i) ^ (i < b.length ? b.codeUnitAt(i) : 0);
    }
    return differs == 0;
  }
}

/// A client of Studio's MCP server and the key it signs with.
final class McpSigner {
  const McpSigner(this.client, this.key);

  /// Its id.
  final String client;
  final List<int> key;
}

/// The `Authorization` of a signed request:
/// `Wyrm id=<32 hex>,at=<ms>,nonce=<64 hex>,mac=<64 hex>`.
final class SignedRequest {
  const SignedRequest._(this.client, this.at, this.nonce, this.mac);

  static final _form = RegExp(
    '^Wyrm id=([0-9a-f]{32}),at=([0-9]{1,15}),'
    r'nonce=([0-9a-f]{64}),mac=([0-9a-f]{64})$',
  );

  /// [header] read; null: it is of another form.
  static SignedRequest? of(String header) {
    final m = _form.firstMatch(header);
    return m == null
        ? null
        : SignedRequest._(m[1]!, int.parse(m[2]!), m[3]!, m[4]!);
  }

  /// [ClientProof.nameOf] of its key.
  final String client;

  /// When it was made, in ms since the Unix epoch.
  final int at;
  final String nonce;
  final String mac;
}

/// The signed requests taken lately: none is taken twice.
final class SeenRequests {
  /// How far the clock of a request may be from ours. Both run on one
  /// computer.
  static const window = Duration(seconds: 30);

  final _until = <String, int>{};

  /// Whether a request made [at] with [nonce] may still be taken at [now]
  /// (ms since the Unix epoch).
  bool fresh(int at, String nonce, int now) =>
      (now - at).abs() <= window.inMilliseconds && !_until.containsKey(nonce);

  /// Takes it, unless it came in the meantime.
  bool take(int at, String nonce, int now) {
    if (!fresh(at, nonce, now)) {
      return false;
    }
    _until
      ..removeWhere((_, until) => until < now)
      ..[nonce] = at + window.inMilliseconds;
    return true;
  }
}
