import 'dart:async';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/answer_book.dart';
import 'package:models/site_answers.dart';
import 'package:models/site_choice.dart';
import 'package:storage/storage.dart';

import '../../../common/services/interface.dart';
import '../../../wyrm/decode/answer_cache.dart';

/// What the answer cache asks of whoever listens: a write of the site on
/// screen is due.
abstract class AnswerCacheServiceListener {
  void onSaveDue();
}

/// The answers Studio keeps per user and gateway, so a screen shows what
/// it showed while a broker does not answer (docs/design/specs/offline.md
/// §3). In memory always; on disk only with a record id (the gateway told
/// its CA code). Knows nothing of Redux: what a site showed is handed in
/// ([keep]) and taken out ([take]) by actions.
class AnswerCacheService extends DisposableServiceInterface {
  AnswerCacheService({
    required this._listener,
    required this._records,
    required this._clock,
    this.saveEvery = const Duration(seconds: 30),
  });

  final AnswerCacheServiceListener _listener;
  final AnswerRecords _records;
  final DateTime Function() _clock;

  /// How often the site on screen is written while a session is open.
  final Duration saveEvery;

  String? _id;
  var _book = const AnswerBook();
  Timer? _timer;
  Future<void>? _writing;

  /// What is kept now.
  AnswerBook get book => _book;

  /// The record on disk, or null: memory only.
  String? get id => _id;

  /// Opens the record [id] (null: memory only): what it holds is kept in
  /// memory, and, with a record, writes are due every [saveEvery].
  Future<void> open(String? id) async {
    close();
    _id = id;
    if (id != null) {
      final text = await _records.read(id);
      final book = text == null ? null : answerBookOf(text, now: _clock());
      if (_id == id && book != null) {
        _book = book;
      }
      // memory only needs no write: what a site showed is kept when it
      // is left and when the socket is lost
      _timer = Timer.periodic(saveEvery, (_) => _listener.onSaveDue());
    }
  }

  /// What [site] showed when it was kept; null when nothing is.
  SiteAnswers? take(String site) => _book.sites[site];

  /// The sites the switcher offered when they were kept.
  IList<SiteChoice> get choices => _book.choices;

  /// Keeps what [answers] holds in memory, and the switcher's [choices];
  /// writes it to disk when there is a record (one write at a time, the
  /// last one wins).
  void keep(SiteAnswers answers, {IList<SiteChoice>? choices}) {
    _book = _book.copyWith(
      sites: _book.sites.add(answers.site, answers),
      choices: choices ?? _book.choices,
    );
    final id = _id;
    if (id != null) {
      _writing = _write(id, _writing);
    }
  }

  /// The writes started, ended: for a test, and before the record is
  /// forgotten.
  Future<void> flush() async => _writing;

  Future<void> _write(String id, Future<void>? before) async {
    await before;
    // a record closed or forgotten meanwhile is not written back
    if (_id != id || _book.sites.isEmpty) {
      return;
    }
    try {
      await _records.write(id, answersText(_book), _clock());
    } on Object catch (e) {
      logger.warning('answer cache: write failed: $e');
    }
  }

  /// Forgets the record: on disk and in memory (an explicit sign-out).
  Future<void> forget() async {
    final id = _id;
    close();
    await flush();
    if (id != null) {
      await _records.delete(id);
    }
  }

  /// Drops what is kept in memory and stops the writes (the session
  /// closed); the record on disk stays.
  void close() {
    _timer?.cancel();
    _timer = null;
    _id = null;
    _book = const AnswerBook();
  }

  @override
  Future<void> dispose() async {
    close();
    await super.dispose();
  }
}
