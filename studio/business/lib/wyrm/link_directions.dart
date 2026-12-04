import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/catalog_row.dart';
import 'package:models/link_direction.dart';
import 'package:models/link_group.dart';
import 'package:models/link_info.dart';
import 'package:models/output_row.dart';

/// Where the data of each of [links] goes (ADR 0056), by link id, from
/// what the broker says: the link's row of `attr.outputs` on
/// `sys/upstream` first (the broker places an installed package there
/// even when its repository no longer lists it), else the `attr.catalog`
/// row of its driver (`driver:<code>`) or of its package
/// (`package:<name>`). A link neither names is left out: it brings data
/// in, as the broker reads a link it cannot place.
IMap<String, LinkDirection> linkDirectionsOf(
  Iterable<LinkInfo> links, {
  Map<String, CatalogRow>? catalog,
  Iterable<OutputRow>? outputs,
}) {
  final out = {for (final o in outputs ?? const <OutputRow>[]) o.link: o};
  return {
    for (final l in links)
      l.id: ?(out[l.id]?.direction ?? catalog?[_rowId(l)]?.direction),
  }.lock;
}

/// The links of one [group] of Links (ADR 0056 §5), in list order.
final class LinksInGroup {
  const LinksInGroup(this.group, this.links);

  final LinkGroup group;
  final List<LinkInfo> links;
}

/// [links] under each [LinkGroup] that holds one of them, in the groups'
/// order, each link by its direction in [directions] (none: it brings data
/// in). A link that is both ways is in Devices and in Outputs; a group
/// with no link is left out.
List<LinksInGroup> linkGroupsOf(
  Iterable<LinkInfo> links,
  Map<String, LinkDirection> directions,
) => [
  for (final g in LinkGroup.values)
    if ([
          for (final l in links)
            if (g.holds(directions[l.id] ?? LinkDirection.inward)) l,
        ]
        case final held when held.isNotEmpty)
      LinksInGroup(g, held),
];

/// The `attr.catalog` row id of what [l] runs.
String _rowId(LinkInfo l) => switch (l.packageName) {
  final p? => 'package:$p',
  null => 'driver:${l.driver}',
};
