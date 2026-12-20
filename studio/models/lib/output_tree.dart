import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'grant.dart';

part 'output_tree.freezed.dart';

/// What the tree of the output picked on Sites says beyond its row of
/// `attr.outputs`: read when it is picked, and again after an action on it.
/// The actions themselves are the nodes' own (`nodes.detail`).
@freezed
abstract class OutputTree with _$OutputTree {
  const factory OutputTree({
    /// The link: its tree is `downstream/<link>`.
    required String link,

    /// Its root offers `add_upstream` (a platform link, ADR 0074): the
    /// folders under it are its upstreams.
    @Default(false) bool adds,

    /// The upstreams of the link, by their nodes' names, in the tree's
    /// order; empty for a link that has none or offers none.
    @Default(IListConst([])) IList<String> upstreams,

    /// What the link may reach outside its own branch
    /// (`sys/links/<id>` `attr.grants`, ADR 0013), `{site}` as the broker
    /// stores it; null when the reader may not see it (not read).
    IList<Grant>? grants,
  }) = _OutputTree;
}
