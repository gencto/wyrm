import 'dart:convert';

import 'base_key_value_storage.dart';

/// One published version of a project, as the list names it.
final class StoredVersionEntry {
  const StoredVersionEntry({
    required this.number,
    required this.who,
    required this.whenUs,
  });

  /// 1, 2, …: it grows by one with each publish.
  final int number;

  /// Who published it (the gateway user's name).
  final String who;

  /// When, µs since the Unix epoch (UTC).
  final int whenUs;

  Map<String, Object?> _toMap() => {'n': number, 'who': who, 'when': whenUs};

  static StoredVersionEntry? _of(Object? v) => switch (v) {
    {'n': final int n, 'who': final String who, 'when': final int at} =>
      StoredVersionEntry(number: n, who: who, whenUs: at),
    _ => null,
  };
}

/// A view project as it is listed (docs/studio.md §7.9,
/// docs/design/specs/views-builder.md): no documents.
final class StoredProjectEntry {
  const StoredProjectEntry({
    required this.id,
    required this.title,
    required this.createdUs,
    this.tags = const [],
    this.description = '',
    this.style,
    this.groups = const [],
    this.legacyRoles = const [],
    this.pages = const [],
    this.changedUs,
    this.changedBy = '',
    this.versions = const [],
    this.draftChanged = false,
    this.writes = false,
    this.artifactsInBrowser,
    this.withdrawn = false,
  });

  /// The manifest's `id`.
  final String id;

  /// The manifest's `title`: the project's name.
  final String title;

  /// When Studio first kept it, µs since the Unix epoch (UTC).
  final int createdUs;

  /// Free labels the list filters by.
  final List<String> tags;
  final String description;

  /// The style guide the project names; null: Studio's.
  final String? style;

  /// The company groups whose people may open the published project
  /// (key `groups`); empty: everyone who may use the viewer.
  final List<String> groups;

  /// The gateway roles an entry kept before groups named (key `access`,
  /// read only while the entry names no group): while there are any, only
  /// admins open the project. Saves and publishes keep them;
  /// [ViewProjects.setMeta] drops them.
  final List<String> legacyRoles;

  /// The titles of the draft's pages, in the manifest's order.
  final List<String> pages;

  /// When the draft was saved last (null: as [createdUs]) and by whom.
  final int? changedUs;
  final String changedBy;

  /// The published versions, the first one first.
  final List<StoredVersionEntry> versions;

  /// The draft differs from the last version (false with no version).
  final bool draftChanged;

  /// The project may set values and run actions; off: it only shows.
  final bool writes;

  /// Its HTML pages are drawn in a browser too; null: nobody decided
  /// (the default is not the store's to know).
  final bool? artifactsInBrowser;

  /// The publication was taken back: the versions stay, no viewer opens
  /// them until it is published again.
  final bool withdrawn;

  StoredProjectEntry _with({
    String? title,
    List<String>? tags,
    String? description,
    String? Function()? style,
    List<String>? groups,
    List<String>? legacyRoles,
    List<String>? pages,
    int? changedUs,
    String? changedBy,
    List<StoredVersionEntry>? versions,
    bool? draftChanged,
    bool? writes,
    bool? artifactsInBrowser,
    bool? withdrawn,
  }) => StoredProjectEntry(
    id: id,
    title: title ?? this.title,
    createdUs: createdUs,
    tags: tags ?? this.tags,
    description: description ?? this.description,
    style: style == null ? this.style : style(),
    groups: groups ?? this.groups,
    legacyRoles: legacyRoles ?? this.legacyRoles,
    pages: pages ?? this.pages,
    changedUs: changedUs ?? this.changedUs,
    changedBy: changedBy ?? this.changedBy,
    versions: versions ?? this.versions,
    draftChanged: draftChanged ?? this.draftChanged,
    writes: writes ?? this.writes,
    artifactsInBrowser: artifactsInBrowser ?? this.artifactsInBrowser,
    withdrawn: withdrawn ?? this.withdrawn,
  );

  Map<String, Object?> _toMap() => {
    'id': id,
    'title': title,
    'created': createdUs,
    'tags': tags,
    'description': description,
    'style': style,
    'groups': groups,
    if (legacyRoles.isNotEmpty) 'access': legacyRoles,
    'pages': pages,
    'changed': changedUs,
    'changedBy': changedBy,
    'versions': [for (final v in versions) v._toMap()],
    'draftChanged': draftChanged,
    'writes': writes,
    'artifactsInBrowser': ?artifactsInBrowser,
    'withdrawn': withdrawn,
  };

  static List<String> _texts(Object? v) => [
    if (v is List<Object?>)
      for (final t in v)
        if (t is String) t,
  ];

  /// An entry written before the builder has only the first three fields.
  static StoredProjectEntry? _of(Object? v) => switch (v) {
    {
      'id': final String id,
      'title': final String title,
      'created': final int created,
    } =>
      StoredProjectEntry(
        id: id,
        title: title,
        createdUs: created,
        tags: _texts(v['tags']),
        description: switch (v['description']) {
          final String d => d,
          _ => '',
        },
        style: switch (v['style']) {
          final String s => s,
          _ => null,
        },
        groups: _texts(v['groups']),
        // A role list of an entry from before groups is never read as
        // groups: role names and group names are not the same thing.
        legacyRoles: _texts(v['groups']).isEmpty
            ? _texts(v['access'])
            : const [],
        pages: _texts(v['pages']),
        changedUs: switch (v['changed']) {
          final int t => t,
          _ => null,
        },
        changedBy: switch (v['changedBy']) {
          final String w => w,
          _ => '',
        },
        versions: [
          if (v['versions'] case final List<Object?> all)
            for (final e in all) ?StoredVersionEntry._of(e),
        ],
        draftChanged: v['draftChanged'] == true,
        writes: v['writes'] == true,
        // nothing kept: nobody decided, and the store has no opinion.
        // Something that is not a yes or a no: off.
        artifactsInBrowser: switch (v['artifactsInBrowser']) {
          final bool on => on,
          null => null,
          _ => false,
        },
        withdrawn: v['withdrawn'] == true,
      ),
    _ => null,
  };
}

/// What a person may change of a project without touching its documents.
final class StoredProjectMeta {
  const StoredProjectMeta({
    required this.title,
    this.tags = const [],
    this.description = '',
    this.style,
    this.groups = const [],
    this.writes = false,
    this.artifactsInBrowser,
  });

  final String title;
  final List<String> tags;
  final String description;
  final String? style;

  /// The company groups whose people may open it; empty: everyone.
  final List<String> groups;

  /// The project may set values and run actions.
  final bool writes;

  /// Its HTML pages are drawn in a browser too; null: nobody decided
  /// (the default is not the store's to know).
  final bool? artifactsInBrowser;
}

/// What names and labels a project beside its title, as an accepted draft
/// changes it (ADR 0058): who may open it and what it may set are not here.
final class StoredLabels {
  const StoredLabels({this.tags = const [], this.description = '', this.style});

  final List<String> tags;
  final String description;
  final String? style;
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

  /// The key of the documents of version [n] of the project [id].
  static String versionKey(String id, int n) => 'viewProject/$id/v/$n';

  Future<void> _putList(List<StoredProjectEntry> all) => _storage.put(
    listKey,
    jsonEncode([for (final e in all) e._toMap()]),
  );

  static List<StoredProjectEntry> _put(
    List<StoredProjectEntry> all,
    StoredProjectEntry entry,
  ) => [
    for (final e in all)
      if (e.id != entry.id) e,
    entry,
  ]..sort((a, b) => a.createdUs.compareTo(b.createdUs));

  static bool _same(Map<String, String> a, Map<String, String> b) =>
      a.length == b.length && a.entries.every((e) => b[e.key] == e.value);

  /// Keeps [project] as the draft (its documents replace the ones kept
  /// under its id) and returns the list. A project kept before keeps its
  /// created time, its labels and its versions; a new one is created at
  /// [nowUs] (µs since the epoch, UTC). [who] saved it; [pages] are the
  /// titles of its pages, [labels] its labels (null: as they were).
  Future<List<StoredProjectEntry>> save(
    StoredProject project, {
    required int nowUs,
    String who = '',
    List<String>? pages,
    StoredLabels? labels,
  }) async {
    final all = await list();
    final was = all.where((e) => e.id == project.id).firstOrNull;
    final last = was?.versions.lastOrNull;
    final published = last == null
        ? null
        : await readVersion(project.id, last.number);
    final entry =
        (was ??
                StoredProjectEntry(
                  id: project.id,
                  title: project.title,
                  createdUs: nowUs,
                ))
            ._with(
              title: project.title,
              tags: labels?.tags,
              description: labels?.description,
              style: labels == null ? null : () => labels.style,
              pages: pages,
              changedUs: nowUs,
              changedBy: who,
              draftChanged:
                  published != null && !_same(published.docs, project.docs),
            );
    final next = _put(all, entry);
    await _storage.put(docsKey(project.id), jsonEncode(project._toMap()));
    await _putList(next);
    return next;
  }

  /// Changes what names and labels the project [id]; its documents stay.
  /// The groups replace an old role list ([StoredProjectEntry.legacyRoles]).
  /// The list as it is when no such project is kept.
  Future<List<StoredProjectEntry>> setMeta(
    String id,
    StoredProjectMeta meta,
  ) async {
    final all = await list();
    final was = all.where((e) => e.id == id).firstOrNull;
    if (was == null) {
      return all;
    }
    final next = _put(
      all,
      was._with(
        title: meta.title,
        tags: meta.tags,
        description: meta.description,
        style: () => meta.style,
        groups: meta.groups,
        legacyRoles: const [],
        writes: meta.writes,
        artifactsInBrowser: meta.artifactsInBrowser,
      ),
    );
    await _putList(next);
    return next;
  }

  /// Publishes the draft of the project [id] as its next version (a copy of
  /// its documents, kept for good) and returns the list. The list as it is
  /// when there is no such project or its draft does not read.
  Future<List<StoredProjectEntry>> publish(
    String id, {
    required String who,
    required int nowUs,
  }) async {
    final all = await list();
    final was = all.where((e) => e.id == id).firstOrNull;
    final draft = await read(id);
    if (was == null || draft == null) {
      return all;
    }
    final n = (was.versions.lastOrNull?.number ?? 0) + 1;
    await _storage.put(versionKey(id, n), jsonEncode(draft._toMap()));
    final next = _put(
      all,
      was._with(
        versions: [
          ...was.versions,
          StoredVersionEntry(number: n, who: who, whenUs: nowUs),
        ],
        draftChanged: false,
        withdrawn: false,
      ),
    );
    await _putList(next);
    return next;
  }

  /// Takes the publication of the project [id] back: its versions stay,
  /// no viewer opens them until it is published again. The list as it is
  /// when the project has no version.
  Future<List<StoredProjectEntry>> unpublish(String id) async {
    final all = await list();
    final was = all.where((e) => e.id == id).firstOrNull;
    if (was == null || was.versions.isEmpty || was.withdrawn) {
      return all;
    }
    final next = _put(all, was._with(withdrawn: true));
    await _putList(next);
    return next;
  }

  /// Version [n] of the project [id] with its documents, or null.
  Future<StoredProject?> readVersion(String id, int n) async {
    final text = await _storage.get<String>(versionKey(id, n));
    if (text == null) {
      return null;
    }
    try {
      return StoredProject._of(jsonDecode(text));
    } on Object {
      return null;
    }
  }

  /// Removes the project [id]: its draft, its versions, its focus.
  Future<List<StoredProjectEntry>> remove(String id) async {
    final all = await list();
    final was = all.where((e) => e.id == id).firstOrNull;
    if (was == null) {
      return all;
    }
    for (final v in was.versions) {
      await _storage.delete(versionKey(id, v.number));
    }
    await _storage.delete(docsKey(id));
    await setFocused(id, on: false);
    final next = [
      for (final e in all)
        if (e.id != id) e,
    ];
    await _putList(next);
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
