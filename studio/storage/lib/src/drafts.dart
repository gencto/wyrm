import 'dart:convert';

import 'base_key_value_storage.dart';

/// The inbox of drafts as it is stored: the texts are `business`'s own
/// JSON, one per draft.
final class StoredInbox {
  const StoredInbox({this.next = 1, this.drafts = const {}});

  /// The number of the next draft: an id is never given twice, for the
  /// author of a draft asks by it later.
  final int next;

  /// Id → text, the newest first.
  final Map<String, String> drafts;
}

/// What assistants proposed and the person has not cleared (ADR 0058,
/// amendment 2). The index is one key; each draft (up to 2 MiB) is a key of
/// its own, written only when it changed.
final class Drafts {
  const Drafts(this._storage);

  static const key = 'draftInbox';

  /// The id of the draft with the number [n].
  static String idOf(int n) => 'd-$n';

  /// The key of the text of the draft [id].
  static String draftKey(String id) => '$key/$id';

  /// The key of the number of the next draft, kept beside the index: an
  /// index that does not read must not start the numbers again.
  static const nextKey = '$key.next';

  /// How many numbers back the texts are looked for when the index does not
  /// read.
  static const _lookBack = 10000;

  final BaseKeyValueStorage _storage;

  Future<StoredInbox> read() async {
    final index = await _index();
    return StoredInbox(
      next: index.next,
      drafts: {
        for (final id in index.ids)
          id: ?await _storage.get<String>(draftKey(id)),
      },
    );
  }

  /// Keeps the drafts [ids] (the newest first), [changed] of them with a
  /// new text, and drops every other. The number of the next draft is
  /// written first, and a draft's text before the index names it.
  Future<void> write({
    required int next,
    required List<String> ids,
    Map<String, String> changed = const {},
  }) async {
    final was = await _index();
    await _storage.put(nextKey, next);
    for (final MapEntry(key: id, value: text) in changed.entries) {
      await _storage.put(draftKey(id), text);
    }
    await _storage.put(key, jsonEncode({'next': next, 'ids': ids}));
    for (final id in was.ids) {
      if (!ids.contains(id)) {
        await _storage.delete(draftKey(id));
      }
    }
  }

  Future<_Index> _index() async {
    final text = await _storage.get<String>(key);
    try {
      if (text != null) {
        if (jsonDecode(text) case {
          'next': final int next,
          'ids': final List<Object?> ids,
        }) {
          return _Index(next, ids.whereType<String>().toList());
        }
      }
    } on FormatException {
      // found again below
    }
    return _found();
  }

  /// The index, when the stored one does not read: the number from its own
  /// key, and the drafts whose texts are there, the newest first. So no id
  /// is given twice, the drafts come back, and the next [write] drops the
  /// texts it does not name. With no number kept either (nothing was ever
  /// written) the inbox is empty.
  Future<_Index> _found() async {
    final next = switch (await _storage.get<Object?>(nextKey)) {
      final int n when n >= 1 => n,
      _ => 1,
    };
    final ids = <String>[];
    for (var n = next - 1; n >= 1 && n >= next - _lookBack; n--) {
      final id = idOf(n);
      if (await _storage.get<Object?>(draftKey(id)) != null) {
        ids.add(id);
      }
    }
    return _Index(next, ids);
  }
}

final class _Index {
  const _Index(this.next, this.ids);

  final int next;
  final List<String> ids;
}
