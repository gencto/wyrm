import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../artifacts/artifact_port.dart';
import '../charts/trend.dart';
import 'view_project_shell.dart';

/// What the views lab's stage and a preview window draw: one page of a
/// view (its surface and the values it reads) and the project around it.
final class ViewStageVm extends Equatable {
  const ViewStageVm({
    required this.surfaceId,
    required this.messages,
    required this.data,
    required this.format,
    this.shell,
    this.busy = false,
    this.opening = false,
    this.artifact,
  });

  final String surfaceId;

  /// The document's lines, as the surface takes them.
  final IList<String> messages;

  /// The surface's data model: path → value.
  final IMap<String, Object> data;
  final TrendFormat format;

  /// The project's frame and menu around the page; null for a page
  /// shown alone.
  final ViewProjectVm? shell;

  /// An action of the page is running: the surface shows it and starts no
  /// other one.
  final bool busy;

  /// The lab reads its samples and catalog: a loader stands in for the
  /// page.
  final bool opening;

  /// The page is an HTML file (ADR 0058), drawn in place of a surface.
  final ArtifactVm? artifact;

  @override
  List<Object?> get props => [
    surfaceId,
    messages,
    data,
    format,
    shell,
    busy,
    opening,
    artifact,
  ];
}
