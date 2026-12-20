import 'package:freezed_annotation/freezed_annotation.dart';

import 'output_row.dart';

part 'site_output.freezed.dart';

/// One way data leaves the site, as Sites draws it: an output link
/// ([row]). A link is one output, whatever it sends to (a platform link
/// with several upstreams too, ADR 0074).
@freezed
abstract class SiteOutput with _$SiteOutput {
  const factory SiteOutput({required OutputRow row}) = _SiteOutput;

  const SiteOutput._();

  /// Its node under `downstream`: `<link>`. Its `status`, `error`,
  /// `last_sent` and `backlog` are leaves of it.
  String get path => row.link;
}
