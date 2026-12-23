import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

part 'view_artifact.freezed.dart';

/// An HTML page placed in a view project (ADR 0058): its file and what it
/// may ask the host for, as the place that holds it declares them (a page
/// of kind `html` of the manifest, or a part `Artifact`).
@freezed
abstract class ViewArtifact with _$ViewArtifact {
  const factory ViewArtifact({
    /// The name of its file among the project's files.
    required String file,

    /// The key patterns it may read (Zenoh wildcards).
    @Default(IListConst([])) IList<String> reads,

    /// The key patterns it may set, or run actions of.
    @Default(IListConst([])) IList<String> writes,

    /// The stored DQL queries it may read, as `dql:<name>`.
    @Default(IListConst([])) IList<String> queries,

    /// *Allow setting values* was given for the file whose SHA-256 this is
    /// (hex); null: to nobody. It holds for those bytes only: under other
    /// bytes every write is refused and nobody is asked.
    String? allowWrites,
  }) = _ViewArtifact;
}
