import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';

/// A point the session reads whose values a watch records (ADR 0062).
final class ReadablePointVm extends Equatable {
  const ReadablePointVm({required this.key, required this.path});

  /// The point's full key (what a pick passes back).
  final String key;

  /// The key below the site, as the row shows it.
  final String path;

  @override
  List<Object?> get props => [key, path];
}

/// History for a session that does not manage the watch groups (ADR 0062):
/// the recorded points it may read, found in the sections its role
/// reaches. `HistoryScreen` lists them in place of the groups.
final class ReadableHistoryVm extends Equatable {
  const ReadableHistoryVm({
    required this.site,
    this.points = const IListConst([]),
    this.searching = false,
    this.capped = false,
  });

  final String site;
  final IList<ReadablePointVm> points;

  /// The tree is still being walked.
  final bool searching;

  /// The walk stopped at its bound: there may be more points.
  final bool capped;

  @override
  List<Object?> get props => [site, points, searching, capped];
}
