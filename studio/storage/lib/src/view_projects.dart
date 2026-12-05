import 'dart:convert';

import 'base_key_value_storage.dart';

/// A view project as it is listed (docs/studio.md §7.9): no documents.
final class StoredProjectEntry {
  const StoredProjectEntry({
    required this.id,
    required this.title,
    required this.createdUs,
  });

  /// The manifest's `id`.
  final String id;

  /// The manifest's `title`.
  final String title;

  /// When Studio first kept it, µs since the Unix epoch (UTC).
  final int createdUs;

  Map<String, Object?> _toMap() => {
    'id': id,
    'title': title,
    'created': createdUs,
  };

  static StoredProjectEntry? _of(Object? v) => switch (v) {
    {
      'id': final String id,
      'title': final String title,
      'created': final int created,
    } =>
      StoredProjectEntry(id: id, title: title, createdUs: created),
    _ => null,
  };
}

/// A view project with its documents: the manifest's file name and every
/// file it names (the manifest among them), file name → text.
final class StoredProject {
  const StoredProject({
    required this.id,
    required this.title,
    required this.manifest,
    required this.docs,
  });

  final String id;
  final String title;

  /// The file name of the manifest among [docs].
  final String manifest;

  final Map<String, String> docs;

  Map<String, Object?> _toMap() => {
    'id': id,
    'title': title,
    'manifest': manifest,
    'docs': docs,
  };

  static StoredProject? _of(Object? v) => switch (v) {
    {
      'id': final String id,
      'title': final String title,
      'manifest': final String manifest,
      'docs': final Map<String, Object?> docs,
    } =>
      StoredProject(
        id: id,
        title: title,
        manifest: manifest,
        docs: {
          for (final MapEntry(:key, :value) in docs.entries)
            if (value is String) key: value,
        },
      ),
    _ => null,
  };
}

/// The view projects Studio keeps on this computer (owner decision
/// 2026-12-02: the projects live in Studio, not on the broker). The list is
/// one key (a JSON list of [StoredProjectEntry]); each project's documents
/// are a key of their own, read only when the project is opened. A value
/// that does not read is dropped, never half-used.
final class ViewProjects {
  const ViewProjects(this._storage);

  static const listKey = 'viewProjects';

  /// The ids of the projects whose preview window keeps the focus: over
  /// other windows, in front when it opens (a JSON list).
  static const focusedKey = 'viewProjectsFocused';

  /// The key of the documents of the project [id].
  static String docsKey(String id) => 'viewProject/$id';

  final BaseKeyValueStorage _storage;

  /// Every project kept, the first one kept first.
  Future<List<StoredProjectEntry>> list() async {
    final text = await _storage.get<String>(listKey);
    if (text == null) {
      return const [];
    }
    try {
      final all = [
        for (final v in jsonDecode(text) as List<Object?>)
          ?StoredProjectEntry._of(v),
      ]..sort((a, b) => a.createdUs.compareTo(b.createdUs));
      return all;
    } on Object {
      return const [];
    }
  }

  /// The project [id] with its documents, or null when it is not kept (or
  /// does not read).
  Future<StoredProject?> read(String id) async {
    final text = await _storage.get<String>(docsKey(id));
    if (text == null) {
      return null;
    }
    try {
      return StoredProject._of(jsonDecode(text));
    } on Object {
      return null;
    }
  }

  /// Keeps [project] (its documents replace the ones kept under its id) and
  /// returns the list. A project kept before keeps its created time; a new
  /// one is created at [nowUs] (µs since the epoch, UTC).
  Future<List<StoredProjectEntry>> save(
    StoredProject project, {
    required int nowUs,
  }) async {
    final all = await list();
    final was = all.where((e) => e.id == project.id).firstOrNull;
    final entry = StoredProjectEntry(
      id: project.id,
      title: project.title,
      createdUs: was?.createdUs ?? nowUs,
    );
    final next = [
      for (final e in all)
        if (e.id != project.id) e,
      entry,
    ]..sort((a, b) => a.createdUs.compareTo(b.createdUs));
    await _storage.put(docsKey(project.id), jsonEncode(project._toMap()));
    await _storage.put(
      listKey,
      jsonEncode([for (final e in next) e._toMap()]),
    );
    return next;
  }

  /// The projects whose preview window keeps the focus. By default a
  /// preview opens behind the work in hand and stays a window like any
  /// other (owner, 2026-12-05).
  Future<Set<String>> focused() async {
    final text = await _storage.get<String>(focusedKey);
    if (text == null) {
      return const {};
    }
    try {
      return {
        for (final v in jsonDecode(text) as List<Object?>)
          if (v is String) v,
      };
    } on Object {
      return const {};
    }
  }

  /// Whether the preview window of the project [id] keeps the focus.
  Future<void> setFocused(String id, {required bool on}) async {
    final now = {...await focused()};
    if (on ? !now.add(id) : !now.remove(id)) {
      return;
    }
    await _storage.put(focusedKey, jsonEncode(now.toList()..sort()));
  }
}
