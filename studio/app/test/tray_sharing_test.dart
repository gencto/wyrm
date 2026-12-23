// What Studio's icon in the tray says of shared views (docs/studio.md
// §7.9): served now, by whom they can be opened.
import 'package:app/mappers/tray_mappers.dart';
import 'package:business/redux/views/models/views_state.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_project_entry.dart';
import 'package:models/view_share.dart';
import 'package:models/view_version_entry.dart';
import 'package:ui/shell/tray_menu.dart';

void main() {
  final draft = ViewProjectEntry(
    id: 'boiler',
    title: 'Boiler',
    created: DateTime.utc(2026),
  );
  final published = draft.copyWith(
    versions: [
      ViewVersionEntry(number: 1, who: 'ann', published: DateTime.utc(2026)),
    ].lock,
  );
  ViewsState state(ViewProjectEntry p, {int? port, bool network = false}) =>
      ViewsState(
        projects: [p].lock,
        share: ViewShare(on: true, network: network, port: port),
      );

  test('shared only while the server runs and something is published', () {
    expect(traySharingOf(state(published)), TraySharing.off);
    expect(traySharingOf(state(draft, port: 8480)), TraySharing.off);
    expect(
      traySharingOf(state(published.copyWith(withdrawn: true), port: 8480)),
      TraySharing.off,
    );
    expect(traySharingOf(state(published, port: 8480)), TraySharing.here);
    expect(
      traySharingOf(state(published, port: 8480, network: true)),
      TraySharing.network,
    );
    expect(published.trayOf(sharing: true).shared, isTrue);
    expect(published.trayOf(sharing: false).shared, isFalse);
    expect(draft.trayOf(sharing: true).shared, isFalse);
  });
}
