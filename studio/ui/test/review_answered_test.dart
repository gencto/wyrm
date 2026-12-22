import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/overlays/review_panel.dart';
import 'package:ui/theme/common.dart';

/// After an apply the review drawer lists the actions that answered, each
/// with `Show`, also when nothing is staged anymore.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  testWidgets('an answered action is listed with Show, which names it', (
    t,
  ) async {
    final shown = <String>[];
    await t.pumpWidget(
      MaterialApp(
        theme: darkTheme(),
        home: Scaffold(
          body: ReviewPanel(
            cards: const [],
            answered: const [
              AnsweredVm(
                id: 'wy/p/downstream/m/plc1 ▸ export',
                title: 'Export',
                key_: '…/m/plc1',
              ),
              AnsweredVm(id: 'b', title: 'Read device id', key_: '…/m/plc2'),
            ],
            onShow: shown.add,
            labels: const ReviewLabels(
              title: 'No staged changes',
              apply: 'Apply 0 changes',
              discard: 'Discard all',
              empty: 'Nothing staged.',
              note: 'note',
              refused: 'refused',
            ),
            onApply: () {},
            onDiscard: () {},
            onClose: () {},
            onRemove: (_) {},
          ),
        ),
      ),
    );

    expect(find.text('Export answered'), findsOneWidget);
    expect(find.text('…/m/plc1'), findsOneWidget);
    expect(find.text('Read device id answered'), findsOneWidget);
    expect(find.text('Nothing staged.'), findsOneWidget);
    expect(find.text('Show'), findsNWidgets(2));

    await t.tap(find.text('Show').first);
    expect(shown, ['wy/p/downstream/m/plc1 ▸ export']);
  });
}
