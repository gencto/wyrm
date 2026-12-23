import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_labels.dart';
import 'package:models/json_value.dart';
import 'package:models/view_project_entry.dart';
import 'package:storage/storage.dart';

import '../../redux/view_editor/models/view_editor_state.dart';
import 'apply_draft.dart';

/// What the draft on screen changes, as it was read.
sealed class DraftBase {
  const DraftBase();
}

/// A view project of Studio's store; null: there is none.
final class DraftBaseProject extends DraftBase {
  const DraftBaseProject(this.project);

  final DraftProject? project;
}

/// A flow of the broker: its newest definition and version (0: there is
/// none).
final class DraftBaseFlow extends DraftBase {
  const DraftBaseFlow({this.version = 0, this.def});

  final int version;
  final JsonMap? def;
}

/// The project [id] as the builder [e] holds it; null when it is not open
/// there. [entry] is its line in the list.
DraftProject? builderProjectOf(
  ViewEditorState e,
  String? id,
  ViewProjectEntry? entry,
) {
  final manifest = e.manifest;
  return id == null || e.project != id || manifest == null || entry == null
      ? null
      : DraftProject(
          id: id,
          manifest: manifest,
          docs: e.docs,
          labels: labelsOf(entry),
        );
}

/// The name and labels of the project the list names [entry].
DraftLabels labelsOf(ViewProjectEntry entry) => DraftLabels(
  title: entry.title,
  description: entry.description,
  tags: entry.tags,
  style: entry.style,
);

/// The project [p] of the store, listed as [entry].
DraftProject storedProjectOf(StoredProject p, StoredProjectEntry entry) =>
    DraftProject(
      id: p.id,
      manifest: p.manifest,
      docs: p.docs.lock,
      labels: DraftLabels(
        title: entry.title,
        description: entry.description,
        tags: entry.tags.lock,
        style: entry.style,
      ),
    );

/// [l] as the store takes it; null for none.
StoredLabels? storedLabelsOf(DraftLabels? l) => l == null
    ? null
    : StoredLabels(
        tags: l.tags.unlock,
        description: l.description,
        style: l.style,
      );

/// [p] as the store keeps it.
StoredProject storedDraftOf(DraftProject p) => StoredProject(
  id: p.id,
  title: p.labels.title,
  manifest: p.manifest,
  docs: p.docs.unlock,
);
