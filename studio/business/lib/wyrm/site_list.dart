import 'package:models/site_choice.dart';
import 'package:models/site_relation.dart';
import 'package:wyrm_client/wyrm_client.dart' show Child;

import '../redux/services/live_lists/live_lists_dispatcher.dart';
import 'decode/decoded.dart';
import 'decode/peers.dart';

/// Whether an update of the live list of `wy/<home>/downstream` ([change])
/// moves the brokers right below [home] away from the switcher's [choices]:
/// a broker added that is not a choice, a choice gone, or a whole list
/// with another set. A link of that list, or a broker's own change (its
/// `connected`), moves nothing.
bool brokersMoved(
  String home,
  Iterable<SiteChoice> choices,
  ListChange change,
) {
  final known = {
    for (final c in choices)
      if (c.relation == SiteRelation.downstream && c.parent == home) c.site,
  };
  String? brokerOf(Child child) => switch (brokerSiteOf(child)) {
    Valid(:final value) => value,
    _ => null,
  };
  if (change.children case final all?) {
    final listed = {for (final c in all) ?brokerOf(c)};
    return listed.length != known.length || !listed.containsAll(known);
  }
  if (change.child case final one?) {
    final s = brokerOf(one);
    return s != null && !known.contains(s);
  }
  return change.name != null && known.contains(change.name);
}
