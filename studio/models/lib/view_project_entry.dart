import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'view_project_status.dart';
import 'view_version_entry.dart';

part 'view_project_entry.freezed.dart';

/// A view project kept by Studio (docs/studio.md §7.9,
/// docs/design/specs/views-builder.md): what lists name it (the Views
/// workspace, the tray's menu), without its documents.
@freezed
abstract class ViewProjectEntry with _$ViewProjectEntry {
  const factory ViewProjectEntry({
    /// The manifest's `id`.
    required String id,

    /// The manifest's `title`: the project's name.
    required String title,

    /// When Studio first kept it (UTC). Saving it again keeps this.
    required DateTime created,

    /// Free labels the list filters by.
    @Default(IListConst([])) IList<String> tags,
    @Default('') String description,

    /// The style guide the project names; null: Studio's.
    String? style,

    /// The gateway roles that may open the published project; empty:
    /// everyone who logs in.
    @Default(IListConst([])) IList<String> access,

    /// The titles of the draft's pages, in the manifest's order.
    @Default(IListConst([])) IList<String> pages,

    /// When the draft was saved last (null: at [created]) and by whom.
    DateTime? changed,
    @Default('') String changedBy,

    /// The published versions, the first one first.
    @Default(IListConst([])) IList<ViewVersionEntry> versions,

    /// The draft differs from the last version (false with no version).
    @Default(false) bool draftChanged,

    /// The project may set values and run actions; off: it only shows.
    @Default(false) bool writes,

    /// The publication was taken back: the versions stay, no viewer opens
    /// them until it is published again.
    @Default(false) bool withdrawn,
  }) = _ViewProjectEntry;

  const ViewProjectEntry._();

  /// The last published version; null when it was never published.
  ViewVersionEntry? get published => versions.lastOrNull;

  ViewProjectStatus get status => switch (published) {
    null => .neverPublished,
    _ when withdrawn => .withdrawn,
    _ when draftChanged => .draftChanged,
    _ => .published,
  };
}
