import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/output_tree.dart';
import 'package:models/peer.dart';
import 'package:models/site_output.dart';
import 'package:models/site_pick.dart';

part 'peers_state.freezed.dart';

@freezed
abstract class PeersState with _$PeersState {
  const factory PeersState({
    @Default(IMapConst({})) IMap<String, Peer> table,
    @Default(IListConst([])) IList<String> view,
    SitePick? selectedPeer,

    /// The ways data leaves the site (`attr.outputs` of `sys/upstream`,
    /// ADR 0056); null when the broker names none (built before it).
    IList<SiteOutput>? outputs,
    OutputTree? outputTree,
    IList<String>? watching,
  }) = _PeersState;
}
