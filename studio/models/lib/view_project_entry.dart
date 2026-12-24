import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'view_project_meta.dart';
import 'view_project_opening.dart';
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

    /// The company groups whose people may open the published project
    /// (docs/design/specs/views-builder.md, "Who may open"); empty:
    /// everyone who may use the viewer. Admins always may.
    @Default(IListConst([])) IList<String> groups,

    /// The gateway roles a project kept before groups named (its old
    /// `access`): while there are any, only admins open it, until its
    /// details are saved with groups (or none, for everyone).
    @Default(IListConst([])) IList<String> legacyRoles,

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

    /// Its HTML pages (ADR 0058) are drawn in a browser too (on unless a
    /// person turns it off, owner 2026-12-24); off: only in Studio.
    @Default(artifactsInBrowserDefault) bool artifactsInBrowser,

    /// The publication was taken back: the versions stay, no viewer opens
    /// them until it is published again.
    @Default(false) bool withdrawn,
  }) = _ViewProjectEntry;

  const ViewProjectEntry._();

  /// The last published version; null when it was never published.
  ViewVersionEntry? get published => versions.lastOrNull;

  /// Who may open it, as the project names it.
  ViewProjectOpening get opening => switch (this) {
    _ when legacyRoles.isNotEmpty => .adminsOnly,
    _ when groups.isEmpty => .everyone,
    _ => .groups,
  };

  ViewProjectStatus get status => switch (published) {
    null => .neverPublished,
    _ when withdrawn => .withdrawn,
    _ when draftChanged => .draftChanged,
    _ => .published,
  };
}
