import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/alerts/access_token_card.dart';
import 'package:ui/buttons/button.dart';

import 'frames/harness.dart';

/// The card of a gateway behind Cloudflare Access (login.md §6).
void main() {
  setUpAll(() => S.load(const Locale('en')));

  AccessTokenDraft? kept;
  var forgotten = 0;
  setUp(() {
    kept = null;
    forgotten = 0;
  });

  Future<void> show(
    WidgetTester t, {
    AccessTokenNote note = AccessTokenNote.none,
    bool busy = false,
  }) async {
    await t.pumpWidget(
      frame(
        Material(
          child: SingleChildScrollView(
            child: AccessTokenCard(
              vm: AccessTokenCardVm(
                host: 'wyrm.example.com',
                note: note,
                busy: busy,
              ),
              onKeep: (d) => kept = d,
              onForget: () => forgotten++,
            ),
          ),
        ),
      ),
    );
    await t.pump();
  }

  Button keep(WidgetTester t) =>
      t.widget(find.widgetWithText(Button, 'Keep and try again'));

  testWidgets('keeps both texts once both are there', (t) async {
    await show(t);
    expect(
      find.text('Cloudflare Access is in front of wyrm.example.com'),
      findsOneWidget,
    );
    expect(keep(t).onPressed, isNull);
    expect(find.text('Forget the token'), findsNothing);

    final fields = find.byType(TextField);
    await t.enterText(fields.first, 'id.access');
    await t.pump();
    expect(keep(t).onPressed, isNull);
    await t.enterText(fields.last, 's3');
    await t.pump();
    expect(t.widget<TextField>(fields.last).obscureText, isTrue);
    await t.tap(find.text('Keep and try again'));

    expect((kept?.id, kept?.secret), ('id.access', 's3'));
    expect('$kept', isNot(contains('s3')));
  });

  testWidgets('a refused token can be forgotten', (t) async {
    await show(t, note: .refused);
    expect(find.textContaining('Access refused the kept token'), findsOne);
    await t.tap(find.text('Forget the token'));
    expect(forgotten, 1);
  });

  testWidgets('while the gateway is asked nothing can be sent', (t) async {
    await show(t, note: .refused, busy: true);
    await t.tap(find.text('Forget the token'));
    expect((kept, forgotten), (null, 0));
  });
}
