import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import 'package:wyrm_client/wyrm_client.dart' show GatewaySession, platformNet;

/// *Open in browser* (ADR 0057, amendment of 2026-12-14): Studio hands its
/// own gateway session to a browser tab on this computer through a
/// one-time code. The code travels in the link's fragment, which a
/// browser sends to no server and no log keeps; the tab gives it back to
/// Studio's server once, from this computer only, and gets the session.

/// Where a tab gives its code back.
const viewerHandoffPath = '/viewer/api/handoff';

/// How long a code is good for.
const viewerHandoffLife = Duration(seconds: 60);

/// The most codes that wait at once; the oldest goes for a new one.
const viewerHandoffPending = 8;

/// A session as text, for a handoff's answer and the viewer's own keep;
/// [heldSessionOf] reads it back.
String heldSessionText(GatewaySession held) =>
    jsonEncode({'session': held.session, 'exp': held.exp});

/// [text] of [heldSessionText]; null when it does not read.
GatewaySession? heldSessionOf(String? text) {
  if (text == null) {
    return null;
  }
  try {
    return switch (jsonDecode(text)) {
      {'session': final String session, 'exp': final int exp}
          when session.isNotEmpty =>
        GatewaySession(session: session, exp: exp),
      _ => null,
    };
  } on FormatException {
    return null;
  }
}

/// The fragment of a link that carries [code].
String handoffFragment(String code) => 'handoff=$code';

/// The code [page]'s fragment carries; null when it carries none.
String? handoffCodeOf(Uri page) {
  const lead = 'handoff=';
  final f = page.fragment;
  return f.startsWith(lead) && f.length > lead.length
      ? f.substring(lead.length)
      : null;
}

/// The body a tab sends with its [code].
Uint8List handoffAsk(String code) =>
    Uint8List.fromList(utf8.encode(jsonEncode({'code': code})));

/// The code of a body of [handoffAsk]; null when it does not read.
String? handoffAsked(List<int> body) {
  try {
    return switch (jsonDecode(utf8.decode(body))) {
      {'code': final String code} when code.isNotEmpty => code,
      _ => null,
    };
  } on FormatException {
    return null;
  }
}

/// Gives [code] back to the server at [base]: the session Studio handed
/// over, or null when the server does not know the code any more.
Future<GatewaySession?> fetchHandoff(Uri base, String code) async {
  final net = platformNet(null);
  try {
    final reply = await net.send(
      'POST',
      base.resolve(viewerHandoffPath),
      body: handoffAsk(code),
    );
    return reply.status == 200 ? heldSessionOf(utf8.decode(reply.body)) : null;
  } on FormatException {
    return null;
  } finally {
    net.close();
  }
}

/// What one code stands for, and until when.
final class _Waiting {
  const _Waiting(this.text, this.until);

  final String text;
  final DateTime until;
}

/// The codes that wait for their tab. A code is 256 random bits, good for
/// [viewerHandoffLife] and for one [take].
final class ViewerHandoffs {
  ViewerHandoffs({this._clock = DateTime.now, Random? random})
    : _random = random ?? Random.secure();

  final DateTime Function() _clock;
  final Random _random;
  final _waiting = <String, _Waiting>{};

  /// A new code for [text].
  String offer(String text) {
    _sweep();
    while (_waiting.length >= viewerHandoffPending) {
      _waiting.remove(_waiting.keys.first);
    }
    final code = base64Url
        .encode([for (var i = 0; i < 32; i++) _random.nextInt(256)])
        .replaceAll('=', '');
    _waiting[code] = _Waiting(text, _clock().add(viewerHandoffLife));
    return code;
  }

  /// What [code] stands for, once; null for a code that is unknown, used
  /// or too old.
  String? take(String code) {
    _sweep();
    return _waiting.remove(code)?.text;
  }

  /// Forgets every code (the server stopped).
  void clear() => _waiting.clear();

  void _sweep() {
    final now = _clock();
    _waiting.removeWhere((_, w) => !w.until.isAfter(now));
  }
}
