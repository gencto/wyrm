import 'link_direction.dart';

/// A group of links by where their data goes (ADR 0056 §5): Links lists
/// its links under them and Add a link filters its list by one. A link
/// that is both ways is in [devices] and in [outputs].
enum LinkGroup {
  /// Links that bring data in (`in` and `both`).
  devices,

  /// Links that send data out (`out` and `both`).
  outputs,

  /// Links that work inside the site (`site`).
  siteServices;

  /// A link of [direction] is in this group.
  bool holds(LinkDirection direction) => switch (this) {
    devices => direction.enters,
    outputs => direction.leaves,
    siteServices => direction == LinkDirection.site,
  };
}
