import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'link_direction.dart';
import 'link_info.dart';
import 'live_value.dart';
import 'node_info.dart';

part 'site_answers.freezed.dart';

/// What the screens showed of one site, kept when Studio leaves it or
/// loses its broker, and shown again (marked stale) until it is read again
/// (docs/design/specs/offline.md §3). Only what screens read: values, the
/// tree's rows and Links; never a token, a secret, an
/// action's answer or a node's config.
@freezed
abstract class SiteAnswers with _$SiteAnswers {
  const factory SiteAnswers({
    required String site,

    /// When it was kept.
    required DateTime savedAt,

    /// The values under `wy/<site>/`, each with its time and quality.
    @Default(IMapConst({})) IMap<String, LiveValue> values,

    /// The tree's rows (`nodes.table`), their order (`nodes.view`) and the
    /// branches open (`nodes.expanded`).
    @Default(IMapConst({})) IMap<String, NodeInfo> rows,
    @Default(IListConst([])) IList<String> order,
    @Default(ISetConst({})) ISet<String> expanded,

    /// Links (`links.table`, `links.view`, `links.directions`): kept in
    /// memory only, not on disk.
    @Default(IMapConst({})) IMap<String, LinkInfo> links,
    @Default(IListConst([])) IList<String> linkOrder,
    @Default(IMapConst({})) IMap<String, LinkDirection> directions,
  }) = _SiteAnswers;
}
