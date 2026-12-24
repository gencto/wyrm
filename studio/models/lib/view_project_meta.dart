import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

part 'view_project_meta.freezed.dart';

/// What a person sets of a view project without touching its documents
/// (docs/design/specs/views-builder.md): the form of *New view* and of a
/// project's details.
/// Whether a browser draws the HTML pages (ADR 0058) of a project whose
/// person never set the switch: a new project, an imported one, one kept
/// before the switch. The one place that says so (owner, 2026-12-24: on).
const artifactsInBrowserDefault = true;

@freezed
abstract class ViewProjectMeta with _$ViewProjectMeta {
  const factory ViewProjectMeta({
    /// The project's name.
    required String title,

    /// Free labels the list filters by.
    @Default(IListConst([])) IList<String> tags,
    @Default('') String description,

    /// The style guide the project names; null: Studio's.
    String? style,

    /// The company groups whose people may open the published project;
    /// empty: everyone who may use the viewer. Admins always may.
    @Default(IListConst([])) IList<String> groups,

    /// The project may set values and run actions; off: it only shows.
    @Default(false) bool writes,

    /// Its HTML pages (ADR 0058) are drawn in a browser too (on unless a
    /// person turns it off, owner 2026-12-24); off: only in Studio.
    @Default(artifactsInBrowserDefault) bool artifactsInBrowser,
  }) = _ViewProjectMeta;
}
