import 'dart:async';
import 'dart:math' as math;

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/live_value.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../common/services/interface.dart';
import '../../../wyrm/decode/flow_rows.dart';

/// What [FlowWatchService] tells its listener.
abstract class FlowWatchServiceListener {
  /// The port values that changed since the last call (keys of [portKey]:
  /// `in:<node>.<port>`, `out:<node>.<port>`, `param:<node>.<p>`), at most
  /// every [FlowWatchService.flushEvery]. With [reset] the values held
  /// before are dropped first (a snapshot, another flow, the watch ended
  /// for good). The values of the nodes [gone] go before [changed] comes
  /// (a `repeat`'s instances that stopped, spec 06 0.2.44).
  void onPorts(
    Map<String, LiveValue> changed, {
    required bool reset,
    Set<String> gone = const {},
  });

  /// The broker refused the watch for good ([status]: `permission_denied`
  /// when the caller cannot read every source of the flow, `not_supported`
  /// or `not_found` when it has no watch). Null: following again.
  void onRefused(Status? status);

  /// The flow was deployed again as [version]; the stream opens again.
  void onRedeployed(int? version);
}

/// The live values of one deployed flow: `dataflows/<id>` ▸ `watch
/// {max_hz}` (ADR 0038 §3), a stream of rows — a snapshot, then changes, a
/// heartbeat when nothing changed — that ends after its `ttl`, on a
/// redeploy or when the caller goes; then it is opened again. It shows
/// the nodes [only] names (spec 06 0.2.44: one row of a `repeat`), or all.
///
/// A broker without the action (`not_supported`, `not_found`), or one that
/// refuses it (`permission_denied`, `invalid_parameter`), ends it for this
/// flow: the editor shows the values of the definition, and says so only
/// when the caller may not read the flow's sources. `busy` (too many
/// watches of others) is tried again like a failure.
/// Other failures open it again after a back-off that doubles up to
/// [retryMax], so a broker that ends every stream at once is never asked in
/// a loop. A redeploy is no failure: the stream that showed values and then
/// said `redeployed` opens again at once, so the new version's values come
/// without a gap (flow-editor.md §6, "Latency of live values").
class FlowWatchService extends DisposableServiceInterface {
  FlowWatchService({
    required this._listener,
    this.flushEvery = const Duration(milliseconds: 16),
    this.retryFirst = const Duration(seconds: 1),
    this.retryMax = const Duration(seconds: 30),
    this.maxHz = 10,
  });

  final FlowWatchServiceListener _listener;

  /// How often changed values are handed to the listener: values repaint
  /// in batches, never once per sample. One frame at 60 Hz: the rows of
  /// one burst (a snapshot and what follows it) are one state, and a value
  /// waits no longer than the frame that draws it.
  final Duration flushEvery;

  /// The wait before a stream that ended (its ttl) opens again, doubled
  /// up to [retryMax] after each one that ended empty.
  final Duration retryFirst;
  final Duration retryMax;

  /// Rows per second the broker sends at most (the engine takes up to
  /// 20). 10: a recalculated block shows within 100 ms, and a batch costs
  /// only the blocks it reaches (`flowViewOf`).
  final int maxHz;

  WyrmApi? _api;
  String? _flow;
  IList<String> _nodes = const IListConst([]);
  StreamSubscription<Value>? _sub;
  Timer? _retry;
  Timer? _flush;
  var _failures = 0;
  var _refused = false;
  var _reset = false;
  final _pending = <String, LiveValue>{};
  final _gone = <String>{};

  /// The flow followed now (`wy/<site>/dataflows/<id>`), if any.
  String? get flow => _flow;

  /// The nodes of it shown; empty: all of them.
  IList<String> get nodes => _nodes;

  /// The broker has no watch for [flow] or refused it; nothing is retried.
  bool get refused => _refused;

  /// Uses [api]; opens the watch of the flow followed, if any.
  void attach(WyrmApi api) {
    _close();
    _api = api;
    if (_flow != null && !_refused) {
      _open();
    }
  }

  /// Follows [flow] (a full `dataflows/<id>` key), or none for null, all
  /// of its nodes.
  void follow(String? flow) {
    if (flow == _flow && _nodes.isEmpty) {
      return;
    }
    _flow = flow;
    _nodes = const IListConst([]);
    _restart(drop: true);
  }

  /// Shows only [nodes] of the flow followed (empty: all of them): the
  /// stream opens again with them. The values held stay until its
  /// snapshot replaces them (they are the same flow's: a row opened shows
  /// at once), or until it is refused. False when they are the ones shown
  /// already: nothing changes.
  bool only(IList<String> nodes) {
    if (nodes == _nodes) {
      return false;
    }
    _nodes = nodes;
    _restart(drop: false);
    return true;
  }

  /// Opens the stream again; with [drop] the values held go now.
  void _restart({required bool drop}) {
    _close();
    if (_refused) {
      _listener.onRefused(null);
    }
    _refused = false;
    _failures = 0;
    _pending.clear();
    _gone.clear();
    if (drop || _flow == null) {
      _reset = true;
      _schedule();
    }
    if (_flow != null) {
      _open();
    }
  }

  void _open() {
    final api = _api;
    final flow = _flow;
    if (api == null || flow == null) {
      return;
    }
    var rows = 0;
    _sub = api
        .invoke(flow, 'watch', watchArgs(maxHz, nodes: _nodes))
        .listen(
          (r) {
            rows++;
            if (!_onRow(r)) {
              return;
            }
            // Redeployed, the last row: the new version's stream is asked
            // for now, not after the end of this one and a wait. A stream
            // that says nothing else waits like any other, so a broker
            // that answers every watch that way is never asked in a loop.
            unawaited(_sub?.cancel());
            _sub = null;
            if (rows > 1) {
              _failures = 0;
              _retry?.cancel();
              _retry = null;
              _open();
            } else {
              _again(rows);
            }
          },
          onError: (Object e) {
            if (e is WyrmException && _final(e.status.known)) {
              logger.fine('watch $flow: ${e.status.name}');
              _refused = true;
              unawaited(_sub?.cancel());
              _sub = null;
              // What another stream of this flow left goes too.
              _pending.clear();
              _gone.clear();
              _reset = true;
              _schedule();
              _listener.onRefused(e.status.known);
              return;
            }
            logger.fine('watch $flow: $e');
            _again(rows);
          },
          onDone: () => _again(rows),
          cancelOnError: true,
        );
  }

  static bool _final(Status? s) =>
      s == Status.notSupported ||
      s == Status.notFound ||
      s == Status.invalidParameter ||
      s == Status.permissionDenied;

  /// Opens the stream again: soon after one that carried rows, later and
  /// later after ones that ended empty.
  void _again(int rows) {
    _sub = null;
    if (_flow == null || _refused) {
      return;
    }
    _failures = rows > 0 ? 0 : _failures + 1;
    final wait = Duration(
      milliseconds: math.min(
        retryMax.inMilliseconds,
        retryFirst.inMilliseconds * (1 << math.min(_failures, 16)),
      ),
    );
    _retry?.cancel();
    _retry = Timer(rows > 0 ? retryFirst : wait, () {
      _retry = null;
      if (_sub == null) {
        _open();
      }
    });
  }

  /// Takes one row; true when it says the flow was deployed again.
  bool _onRow(Value r) {
    final row = flowRowOf(
      r,
      now: DateTime.now().toUtc(),
    ).orWarn('watch $_flow');
    if (row == null) {
      return false;
    }
    if (row.redeployed) {
      // The last row of a stream: the values belong to another version.
      _pending.clear();
      _gone.clear();
      _reset = true;
      _schedule();
      _listener.onRedeployed(row.version);
      return true;
    }
    if (row.snapshot) {
      _pending.clear();
      _gone.clear();
      _reset = true;
    }
    if (row.gone.isNotEmpty) {
      // Before this row's values: an instance may start again at once.
      final gone = row.gone.toSet();
      _pending.removeWhere((k, _) => isKeyOfAny(k, gone));
      _gone.addAll(gone);
    }
    _pending.addAll(row.ports);
    _schedule();
    return false;
  }

  void _schedule() => _flush ??= Timer(flushEvery, flush);

  /// Hands what changed to the listener now.
  void flush() {
    _flush?.cancel();
    _flush = null;
    if (_pending.isEmpty && _gone.isEmpty && !_reset) {
      return;
    }
    final changed = Map.of(_pending);
    final gone = Set.of(_gone);
    final reset = _reset;
    _pending.clear();
    _gone.clear();
    _reset = false;
    _listener.onPorts(changed, reset: reset, gone: gone);
  }

  void _close() {
    unawaited(_sub?.cancel());
    _sub = null;
    _retry?.cancel();
    _retry = null;
  }

  /// Stops the watch and forgets the session; the flow followed is kept.
  void detach() {
    _close();
    _api = null;
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    detach();
    _flush?.cancel();
    _flush = null;
  }
}
