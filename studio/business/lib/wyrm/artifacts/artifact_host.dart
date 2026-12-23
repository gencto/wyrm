import 'dart:async';
import 'dart:convert';

import 'package:logging/logging.dart';
import 'package:models/view_artifact.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../decode/artifact_wire.dart';
import '../decode/view_data.dart';
import 'artifact_page.dart';
import 'artifact_rules.dart';

final _log = Logger('studio.artifact');

/// Why a host stopped its page.
enum ArtifactEnd {
  /// The frame was taken away, or the page left it.
  closed,

  /// The page sent more than a page may.
  flood,

  /// The session ended.
  ended,
}

/// A write a page asks for, as the person is shown it: the host's own
/// words, nothing of the page's.
final class ArtifactAsk {
  const ArtifactAsk({
    required this.file,
    required this.key,
    required this.payload,
    this.action,
  });

  /// The file of the page that asks.
  final String file;
  final String key;

  /// The action to run; null: a value is set.
  final String? action;

  /// The value or the arguments as JSON, the characters nobody sees
  /// written out.
  final String payload;
}

/// The frame of a page, as its host uses it.
abstract interface class ArtifactPage {
  /// Hands [message] to the page.
  void post(String message);

  /// Asks the person; false: no, or the frame is gone.
  Future<bool> ask(ArtifactAsk ask);

  /// The host stopped the page, which must not run on.
  void stopped(ArtifactEnd why);
}

/// How a write the person agreed to came out.
final class ArtifactWritten {
  const ArtifactWritten.done([this.rows = const []]) : error = null;
  const ArtifactWritten.refused(ArtifactError this.error) : rows = const [];

  /// What an action answered.
  final List<Value> rows;

  /// Null: it is done.
  final ArtifactError? error;
}

/// What a host asks of the app around it.
abstract interface class ArtifactApp {
  /// The site of the session, whose DQL link answers the stored queries.
  Future<String> site();

  /// The project on screen may set values and run actions.
  bool get projectWrites;

  /// The site lets artifacts write (`gateway.artifacts.writes`), read from
  /// the gateway now; false when it did not answer.
  Future<bool> siteWrites();

  /// Runs [write], which the person agreed to, with their session.
  Future<ArtifactWritten> run(ArtifactWrite write);
}

/// The host side of `wyrm-bridge/1` for one page (ADR 0058,
/// docs/design/specs/artifacts.md): the only way the page reaches the
/// broker. The page is hostile code: each message is bounded, read into a
/// typed request, held against what the project declares, and only then
/// made with the viewer's session, whose rights hold as everywhere.
final class ArtifactHost {
  ArtifactHost({
    required this.artifact,
    required String html,
    required this._page,
    required this._api,
    required this._app,
    this._onClosed,
    this.flushEvery = const Duration(milliseconds: 100),
    Duration Function()? elapsed,
  }) : _mayAsk = artifactMayWrite(artifact, html),
       _elapsed = elapsed ?? _stopwatch();

  static Duration Function() _stopwatch() {
    final watch = Stopwatch()..start();
    return () => watch.elapsed;
  }

  final ViewArtifact artifact;

  /// A person allowed the bytes in the frame to set values.
  final bool _mayAsk;
  final ArtifactPage _page;
  final WyrmApi _api;
  final ArtifactApp _app;
  final void Function()? _onClosed;

  /// How often changed values are handed over.
  final Duration flushEvery;
  final Duration Function() _elapsed;

  /// The site of the session, once it was asked for.
  String? _site;

  final _subs = <String, StreamSubscription<ValEvent>>{};
  final _values = <String, ArtifactValue>{};
  final _metas = <String, ViewMeta>{};
  final _changed = <String>{};
  final _lists = <String, StreamSubscription<ListUpdate>>{};
  final _children = <String, Map<String, Child>>{};
  final _listed = <String>{};
  Timer? _timer;
  ArtifactLayout? _layout;
  var _greeted = false;
  var _reading = 0;
  var _writing = false;
  var _declined = 0;
  var _open = true;
  var _shown = true;

  /// The messages the page may send now, and when that was counted.
  double _credit = ArtifactLimits.burst.toDouble();
  Duration _counted = Duration.zero;

  bool get isOpen => _open;

  /// The keys followed now.
  Set<String> get following => _subs.keys.toSet();

  /// The frame's size and look; the page is told when they changed.
  void resized(ArtifactLayout now) {
    if (now != _layout) {
      _layout = now;
      if (_greeted) {
        _post(now.message);
      }
    }
  }

  void _post(String message) {
    if (_open) {
      _page.post(message);
    }
  }

  /// Stops the page: closes what it follows. Nothing reaches it, and
  /// nothing of it is heard, from now on.
  void end(ArtifactEnd why) {
    if (!_open) {
      return;
    }
    _open = false;
    _timer?.cancel();
    for (final s in [..._subs.values, ..._lists.values]) {
      unawaited(s.cancel());
    }
    _subs.clear();
    _lists.clear();
    _onClosed?.call();
    if (why != ArtifactEnd.closed) {
      _log.info('the page ${artifact.file} was stopped: ${why.name}');
      _page.stopped(why);
    }
  }

  bool _withinRate() {
    final now = _elapsed();
    final passed = (now - _counted).inMicroseconds / 1e6;
    _counted = now;
    _credit = (_credit + passed * ArtifactLimits.perSecond).clamp(
      0,
      ArtifactLimits.burst.toDouble(),
    );
    if (_credit < 1) {
      return false;
    }
    _credit--;
    return true;
  }

  /// A message of the page, as it came.
  void receive(String message) {
    if (!_open) {
      return;
    }
    // The page's own script sends neither: code that went round it does.
    if (!_withinRate() || message.length > ArtifactLimits.messageLength) {
      end(.flood);
      return;
    }
    switch (artifactMessageOf(message)) {
      case ArtifactUnread(:final id):
        if (id != null) {
          _refuse(id, .badRequest);
        }
      case ArtifactHello(:final id):
        _greeted = true;
        _post(artifactAnswer(id));
        if (_layout case final l?) {
          _post(l.message);
        }
      case final ArtifactFollow r:
        _follow(r);
      case final ArtifactList r:
        _list(r);
      case final ArtifactHistory r:
        _read(r.id, () => _history(r));
      case final ArtifactQuery r:
        _read(r.id, () => _query(r));
      case final ArtifactWrite r:
        unawaited(_write(r));
    }
  }

  void _refuse(int id, ArtifactError error) =>
      _post(artifactRefusal(id, error));

  // Values

  void _follow(ArtifactFollow r) {
    if (r.keys.length > ArtifactLimits.keys) {
      _refuse(r.id, .tooMany);
      return;
    }
    if (!r.on) {
      for (final k in r.keys) {
        unawaited(_subs.remove(k)?.cancel());
        _values.remove(k);
        _changed.remove(k);
        _metas.remove(k);
      }
      _post(artifactAnswer(r.id));
      return;
    }
    final refused = <String, ArtifactValue>{};
    for (final k in r.keys.toSet()) {
      final why = !isArtifactKey(k)
          ? ArtifactError.badKey
          : !artifact.mayRead(k)
          ? ArtifactError.notAllowed
          : !_subs.containsKey(k) && _subs.length >= ArtifactLimits.keys
          ? ArtifactError.tooMany
          : null;
      if (why != null) {
        refused[k] = ArtifactValue(error: why);
        continue;
      }
      if (_subs.containsKey(k)) {
        _mark(k);
        continue;
      }
      _subs[k] = _api
          .subscribe(k)
          .listen(
            (e) => _onValue(k, e),
            onError: (Object e) {
              unawaited(_subs.remove(k)?.cancel());
              _set(k, ArtifactValue(error: artifactErrorOf(e)));
            },
          );
      unawaited(_ask(k));
    }
    _post(artifactAnswer(r.id));
    if (refused.isNotEmpty) {
      _post(artifactValues(refused));
    }
  }

  /// The unit and the decimals of [key], from its `~meta`, once.
  Future<void> _ask(String key) async {
    if (_metas.containsKey(key)) {
      return;
    }
    final ViewMeta meta;
    try {
      meta = viewMetaOf(await _api.meta(key));
    } on Object catch (e) {
      // The value says what is wrong with the key.
      _log.fine('meta $key: ${e.runtimeType}');
      return;
    }
    // Let go meanwhile: nothing of the key is kept.
    if (!_open || !_subs.containsKey(key)) {
      return;
    }
    _metas[key] = meta;
    if (_values.containsKey(key)) {
      _mark(key);
    }
  }

  void _onValue(String key, ValEvent e) => _set(key, switch (e) {
    ValSample(:final sample) => ArtifactValue(
      value: artifactJsonOf(sample.v),
      quality: sample.q,
      t: sample.t,
    ),
    ValRemoved() => const ArtifactValue(),
  });

  void _set(String key, ArtifactValue v) {
    _values[key] = v;
    _mark(key);
  }

  void _mark(String key) {
    if (_values.containsKey(key)) {
      _changed.add(key);
      _schedule();
    }
  }

  /// Whether the frame is on screen: a page scrolled away keeps its last
  /// state and gets no values until it is back.
  void shown({required bool on}) {
    _shown = on;
    if (on && (_changed.isNotEmpty || _listed.isNotEmpty)) {
      _schedule();
    }
  }

  void _schedule() {
    if (_open && _shown) {
      _timer ??= Timer(flushEvery, _flush);
    }
  }

  void _flush() {
    _timer = null;
    if (!_shown) {
      return;
    }
    if (_changed.isNotEmpty) {
      final out = {
        for (final k in _changed)
          if (_values[k] case final v?) k: v.withMeta(_metas[k]),
      };
      _changed.clear();
      _post(artifactValues(out));
    }
    for (final k in _listed) {
      _post(
        artifactChildren(
          k,
          [
            for (final c in (_children[k] ?? const {}).values) ?_told(k, c),
          ].take(ArtifactLimits.children),
        ),
      );
    }
    _listed.clear();
  }

  // Children

  /// What the page is told of [child] of [parent]: all of it when it may
  /// read it, that it is there when it may read something below it, else
  /// nothing.
  ArtifactChild? _told(String parent, Child child) {
    final key = '$parent/${child.name}';
    if (artifact.mayRead(key)) {
      return ArtifactChild.of(parent, child);
    }
    return artifact.maySee(key)
        ? ArtifactChild.of(parent, child, named: true)
        : null;
  }

  void _list(ArtifactList r) {
    final k = r.key;
    if (!r.on) {
      unawaited(_lists.remove(k)?.cancel());
      _children.remove(k);
      _listed.remove(k);
      _post(artifactAnswer(r.id));
      return;
    }
    if (!isArtifactKey(k)) {
      _refuse(r.id, .badKey);
      return;
    }
    if (!artifact.maySee(k)) {
      _refuse(r.id, .notAllowed);
      return;
    }
    if (!_lists.containsKey(k) && _lists.length >= ArtifactLimits.lists) {
      _refuse(r.id, .tooMany);
      return;
    }
    _post(artifactAnswer(r.id));
    if (_lists.containsKey(k)) {
      _relist(k);
      return;
    }
    _lists[k] = _api
        .list(k)
        .listen(
          (u) => _onList(k, u),
          onError: (Object e) {
            unawaited(_lists.remove(k)?.cancel());
            _children.remove(k);
            _listed.remove(k);
            _post(artifactChildren(k, const [], error: artifactErrorOf(e)));
          },
        );
  }

  void _onList(String key, ListUpdate u) {
    final now = _children.putIfAbsent(key, () => {});
    switch (u) {
      case ListRefreshed(:final children):
        now
          ..clear()
          ..addAll({for (final c in children) c.name: c});
      case ChildAdded(:final child) || ChildChanged(:final child):
        now[child.name] = child;
      case ChildRemoved(:final name):
        now.remove(name);
      case ChildConnected() || ChildDisconnected():
        return;
    }
    _relist(key);
  }

  void _relist(String key) {
    if (_children.containsKey(key)) {
      _listed.add(key);
      _schedule();
    }
  }

  // Reads

  void _read(int id, Future<String> Function() answer) {
    if (_reading >= ArtifactLimits.reads) {
      _refuse(id, .busy);
      return;
    }
    _reading++;
    unawaited(
      answer()
          .then(_post)
          .catchError((Object e) => _refuse(id, artifactErrorOf(e)))
          .whenComplete(() => _reading--),
    );
  }

  static int _rows(int? asked) => switch (asked) {
    final n? when n < ArtifactLimits.rows => n,
    _ => ArtifactLimits.rows,
  };

  Future<String> _history(ArtifactHistory r) async {
    if (!isArtifactKey(r.key)) {
      return artifactRefusal(r.id, .badKey);
    }
    if (!artifact.mayRead(r.key)) {
      return artifactRefusal(r.id, .notAllowed);
    }
    final rows = await _api.historyOf(
      r.key,
      from: DateTime.now().toUtc().subtract(r.range).toIso8601String(),
      agg: r.rollup,
      window: r.interval,
      limit: _rows(r.limit),
    );
    return artifactAnswer(r.id, artifactRows(rows));
  }

  Future<String> _query(ArtifactQuery r) async {
    final name = artifactQueryName(r.query);
    if (name == null) {
      return artifactRefusal(r.id, .badKey);
    }
    if (!artifact.mayQuery(r.query)) {
      return artifactRefusal(r.id, .notAllowed);
    }
    final site = _site ??= await _app.site();
    final table = await _api
        .invoke(
          dqlQueryKey(site, name),
          'get_table',
          artifactTableArgs(from: r.from, limit: _rows(r.limit)),
        )
        .first;
    return artifactAnswer(r.id, artifactJsonOf(table));
  }

  // Writes

  Future<void> _write(ArtifactWrite r) async {
    // What the person is shown, written once. A request with a value JSON
    // has no form for (1e999) did not read (`artifactMessageOf`).
    final payload = jsonEncode(r.payload);
    final error = _mayWrite(r, payload);
    if (error != null) {
      _refuse(r.id, error);
      return;
    }
    // One at a time: held from here to the broker's answer.
    try {
      if (!await _app.siteWrites()) {
        _refuse(r.id, .writesOff);
        return;
      }
      if (!_open) {
        return;
      }
      final yes = await _page.ask(
        ArtifactAsk(
          file: artifact.file,
          key: r.key,
          action: switch (r) {
            ArtifactInvoke(:final action) => action,
            ArtifactSet() => null,
          },
          payload: shownPlain(payload),
        ),
      );
      if (!_open) {
        return;
      }
      if (!yes) {
        _declined++;
        _refuse(r.id, .declined);
        return;
      }
      _declined = 0;
      final done = await _app.run(r);
      switch (done.error) {
        case final e?:
          _refuse(r.id, e);
        case null:
          _post(
            artifactAnswer(r.id, switch (r) {
              ArtifactSet() => null,
              ArtifactInvoke() => [
                for (final v in done.rows) artifactJsonOf(v),
              ],
            }),
          );
      }
    } on Object catch (e) {
      _log.warning('a write of ${artifact.file} failed: ${e.runtimeType}');
      _refuse(r.id, .failed);
    } finally {
      _writing = false;
    }
  }

  /// Why [r], whose value or arguments are [payload] as JSON, is refused
  /// before anybody is asked; null when it goes on, and then it holds the
  /// one place for a write.
  ArtifactError? _mayWrite(ArtifactWrite r, String payload) {
    if (!_mayAsk || !_app.projectWrites) {
      return .writesOff;
    }
    if (!isArtifactKey(r.key)) {
      return .badKey;
    }
    final allowed = switch (r) {
      ArtifactSet() => artifact.maySet(r.key),
      ArtifactInvoke(:final action) => artifact.mayInvoke(r.key, action),
    };
    if (!allowed) {
      return .notAllowed;
    }
    if (payload.length > ArtifactLimits.written) {
      return .tooLarge;
    }
    if (_declined >= ArtifactLimits.declines) {
      return .declined;
    }
    if (_writing) {
      return .busy;
    }
    _writing = true;
    return null;
  }
}
