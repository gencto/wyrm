import 'dart:convert';

import 'base_key_value_storage.dart';

/// The answer cache on disk (Studio's docs/design/specs/offline.md §3):
/// one text per record id (a hash of the gateway's CA code and the user),
/// under `answers/<id>`, and an index of the ids with the time each was
/// written. At most [keep] records are kept: writing one more drops the
/// oldest. What the text holds is the caller's; this class never reads
/// it.
final class AnswerRecords {
  const AnswerRecords(this._storage, {this.keep = 8});

  static const index = 'answers';

  final BaseKeyValueStorage _storage;

  /// Records kept on this computer.
  final int keep;

  static String keyOf(String id) => '$index/$id';

  /// The text of record [id], or null.
  Future<String?> read(String id) => _storage.get<String>(keyOf(id));

  /// Writes record [id] at [at] (UTC), and drops the oldest beyond [keep].
  Future<void> write(String id, String text, DateTime at) async {
    final ids = {...await _ids(), id: at.toUtc().microsecondsSinceEpoch};
    final order = ids.keys.toList()
      ..sort((a, b) => ids[b]!.compareTo(ids[a]!));
    for (final old in order.skip(keep)) {
      ids.remove(old);
      await _storage.delete(keyOf(old));
    }
    await _storage.put(keyOf(id), text);
    await _storage.put(index, jsonEncode(ids));
  }

  /// Removes record [id].
  Future<void> delete(String id) async {
    final ids = await _ids()
      ..remove(id);
    await _storage.delete(keyOf(id));
    await (ids.isEmpty
        ? _storage.delete(index)
        : _storage.put(index, jsonEncode(ids)));
  }

  /// The ids and when each was written; an index that does not read is
  /// none.
  Future<Map<String, int>> _ids() async {
    final text = await _storage.get<String>(index);
    if (text == null) {
      return {};
    }
    try {
      return {
        for (final MapEntry(:key, :value)
            in (jsonDecode(text) as Map<String, Object?>).entries)
          if (value is int) key: value,
      };
    } on Object {
      return {};
    }
  }
}
