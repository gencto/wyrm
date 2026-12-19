// The log-in of the viewer of published views (ADR 0057).
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/buttons/log_in_button.dart';
import 'package:ui/pages/viewer_log_in_page.dart';
import 'package:ui/theme/common.dart';

Widget _app(Widget home) => MaterialApp(
  theme: darkTheme(),
  localizationsDelegates: const [S.delegate],
  home: home,
);

void main() {
  testWidgets('the button asks for a log-in only with a user and a password', (
    tester,
  ) async {
    final asked = <String>[];
    await tester.pumpWidget(
      _app(
        ViewerLogInPage(
          vm: ViewerLogInVm(onLogIn: (u, p) => asked.add('$u/$p')),
        ),
      ),
    );
    LogInButton button() => tester.widget(find.byType(LogInButton));
    expect(button().onPressed, isNull);

    await tester.enterText(find.byKey(const ValueKey('viewer-user')), 'ann');
    await tester.pump();
    expect(button().onPressed, isNull);

    await tester.enterText(
      find.byKey(const ValueKey('viewer-password')),
      'secret',
    );
    await tester.pump();
    await tester.tap(find.byType(LogInButton));
    expect(asked, ['ann/secret']);
  });

  testWidgets('a failed log-in shows its text; a busy one asks nothing', (
    tester,
  ) async {
    final asked = <String>[];
    await tester.pumpWidget(
      _app(
        ViewerLogInPage(
          vm: ViewerLogInVm(
            busy: true,
            error: 'no',
            onLogIn: (u, p) => asked.add(u),
          ),
        ),
      ),
    );
    expect(find.byKey(const ValueKey('viewer-error')), findsOneWidget);
    expect(tester.widget<LogInButton>(find.byType(LogInButton)).busy, isTrue);
    await tester.tap(find.byType(LogInButton), warnIfMissed: false);
    expect(asked, isEmpty);
  });

  testWidgets('not available says one text', (tester) async {
    await tester.pumpWidget(_app(const ViewerNotAvailable()));
    expect(find.text(S.current.viewerNotAvailable), findsOneWidget);
  });
}
