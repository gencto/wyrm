import 'package:freezed_annotation/freezed_annotation.dart';

import 'output_row.dart';

part 'site_output.freezed.dart';

/// One way data leaves the site, as Sites draws it: an output link
/// ([row]), or one [target] of a link that sends to several (the
/// built-in `uplink`: one per upstream it publishes to).
@freezed
abstract class SiteOutput with _$SiteOutput {
  const factory SiteOutput({
    required OutputRow row,

    /// The target under the link (`downstream/uplink/<target>`); null for
    /// the link itself.
    String? target,
  }) = _SiteOutput;

  const SiteOutput._();

  /// Its node under `downstream`: `<link>` or `<link>/<target>`. Its
  /// `status`, `error`, `last_sent` and `backlog` are leaves of it.
  String get path => switch (target) {
    final t? => '${row.link}/$t',
    null => row.link,
  };
}
