import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'viewer_record_problem.dart';

part 'viewer_record.freezed.dart';

/// This Studio as a viewer server the gateway knows (ADR 0078): the
/// record of the gateway in use, with what stands in its way now. Public
/// facts only: the private key never leaves its own store.
@freezed
abstract class ViewerRecord with _$ViewerRecord {
  const factory ViewerRecord({
    /// The gateway's id of the record (32 hex digits).
    required String id,
    required String name,

    required int port,

    /// The certificate's end, seconds since the Unix epoch.
    required int notAfter,

    /// SHA-256 of the site CA the viewers' computers are to trust
    /// (`AB:CD:…`).
    required String caFingerprint,

    /// The names and addresses its certificate stands for.
    @Default(IListConst([])) IList<String> names,
    @Default(true) bool enabled,

    /// Why it does not serve as it should; null: nothing is wrong.
    ViewerRecordProblem? problem,

    /// The name of [ViewerRecordProblem.nameRefused].
    @Default('') String refusedName,
  }) = _ViewerRecord;
}
