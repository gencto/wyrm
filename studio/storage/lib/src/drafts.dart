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

  /// The key of the text of the draft [id].
  static String draftKey(String id) => '$key/$id';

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
  /// new text, and drops every other. A draft's text is written before the
  /// index names it.
  Future<void> write({
    required int next,
    required List<String> ids,
    Map<String, String> changed = const {},
  }) async {
    final was = await _index();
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
      return switch (text == null ? null : jsonDecode(text)) {
        {'next': final int next, 'ids': final List<Object?> ids} => _Index(
          next,
          ids.whereType<String>().toList(),
        ),
        _ => const _Index(1, []),
      };
    } on FormatException {
      return const _Index(1, []);
    }
  }
}

final class _Index {
  const _Index(this.next, this.ids);

  final int next;
  final List<String> ids;
}
