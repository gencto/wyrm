import 'package:wyrm_core/wyrm_core.dart';

/// Where a link's data goes (ADR 0056), as the broker names it beside the
/// category of an `attr.catalog` row and of an `attr.outputs` row:
/// into the site, out of it, both ways, or nowhere beyond it. The broker
/// decides it from the category; Studio keeps no table of its own.
enum LinkDirection implements WireName {
  /// `in`: brings data into the site (equipment, test links). Also what a
  /// link with no category, or with one the broker does not know, is.
  inward('in'),

  /// `out`: sends the site's data out (platforms, history sync).
  out('out'),

  /// `both`: takes data in and sends it out (file stores, messaging).
  both('both'),

  /// `site`: works inside the site (apps).
  site('site');

  const LinkDirection(this.wire);

  @override
  final String wire;

  static LinkDirection? fromWire(String wire) =>
      values.where((d) => d.wire == wire).firstOrNull;

  /// Its data leaves the site: an output (`out` or `both`).
  bool get leaves => this == out || this == both;

  /// Its data comes into the site (`in` or `both`).
  bool get enters => this == inward || this == both;
}
