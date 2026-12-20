import 'package:freezed_annotation/freezed_annotation.dart';

import 'site_relation.dart';

part 'site_choice.freezed.dart';

/// A site the top-bar switcher offers: the one logged into, the ones below
/// it (`downstream/<d>`, relayed included) and above it (`upstream/<u>`).
@freezed
abstract class SiteChoice with _$SiteChoice {
  const factory SiteChoice({
    required String site,

    @Default(SiteRelation.self) SiteRelation relation,

    /// The site it is reached through, when not directly.
    String? via,

    /// The site whose `downstream` lists it: the broker right above it, on
    /// the way from the site logged into. Null for that site and for a site
    /// above it.
    String? parent,

    /// The name of its node in `wy/<parent>/downstream`, when it has one:
    /// the point `connected` below that node says whether the broker
    /// answers. The node's name is not always the site's (`attr.site`).
    String? node,
  }) = _SiteChoice;
}
