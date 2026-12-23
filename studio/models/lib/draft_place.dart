import 'package:freezed_annotation/freezed_annotation.dart';

part 'draft_place.freezed.dart';

/// The site a flow's draft was checked on: it is opened there and nowhere
/// else (a new flow has no version that would tell another site).
@freezed
abstract class DraftPlace with _$DraftPlace {
  const factory DraftPlace({
    /// `https://host:port` of the gateway.
    required String gateway,

    /// The site's root, `wy/<site>`.
    required String root,
  }) = _DraftPlace;
}
