import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/indicators/app_icon.dart';
import 'package:ui/indicators/arc_spinner.dart';
import 'package:ui/indicators/biometric_icon.dart';
import 'package:ui/indicators/unlock_method.dart';
import 'package:ui/overlays/lock_overlay.dart';
import 'package:ui/overlays/lock_screen.dart';
import 'package:ui/pages/log_in_data.dart';

import 'frames/harness.dart';

/// The idle lock (ADR 0050 §1.4): no value of the shell in the semantics
/// tree, the shell kept mounted (its state survives), the card's buttons.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  const card = LockCardVm(
    title: 'Studio is locked',
    text: 'olena on plant · locked after 15 min without use.',
    glyph: BiometricGlyph.finger,
    unlockLabel: 'Unlock with Touch ID',
    usePassword: 'Use the password',
    logOut: 'Log out',
    passwordLabel: 'Password for olena',
    unlock: 'Unlock',
  );

  Widget shell(LockCardVm? vm, {VoidCallback? onUnlock}) => frame(
    LockOverlay(
      card: vm,
      onUnlock: onUnlock,
      child: const _Counter(),
    ),
  );

  testWidgets('hides the values from the semantics tree, keeps the shell', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    await tester.pumpWidget(shell(null));
    await tester.tap(find.text('add'));
    await tester.pump();
    expect(find.bySemanticsLabel('supply_temp 21.6 °C · 1'), findsOneWidget);

    var unlocked = 0;
    await tester.pumpWidget(shell(card, onUnlock: () => unlocked++));
    await tester.pumpAndSettle();

    expect(find.bySemanticsLabel(RegExp('supply_temp')), findsNothing);
    expect(find.bySemanticsLabel('Unlock with Touch ID'), findsWidgets);
    await tester.tap(find.bySemanticsLabel('Unlock with Touch ID').first);
    expect(unlocked, 1);

    await tester.pumpWidget(shell(null));
    await tester.pumpAndSettle();
    expect(
      find.bySemanticsLabel('supply_temp 21.6 °C · 1'),
      findsOneWidget,
      reason: 'the shell kept its state under the lock',
    );
    semantics.dispose();
  });

  testWidgets('without a key the card asks for the password', (tester) async {
    String? typed;
    await tester.pumpWidget(
      frame(
        LockOverlay(
          card: card,
          onPassword: (p) => typed = p,
          child: const SizedBox.expand(),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'pw');
    await tester.tap(find.text('Unlock'));
    expect(typed, 'pw');
  });

  group('an OpenID Connect account (#269)', () {
    const entra = SsoMethodData(
      id: 'entra',
      label: 'Microsoft Entra ID',
      icon: AppIcon.markMicrosoft,
    );
    Widget locked({
      required bool keyHere,
      required ValueChanged<String> onSso,
      SsoMethodData sso = entra,
      VoidCallback? onSsoAgain,
      VoidCallback? onSsoCancel,
    }) => frame(
      LockScreen(
        vm: LockScreenVm(
          user: 'olena.k',
          site: 'plant',
          lockAfter: 15,
          method: UnlockMethod.touchId,
          passwordOnly: !keyHere,
          sso: sso,
        ),
        onUnlock: keyHere ? () {} : null,
        onPassword: (_) => fail('no password for this account'),
        onSso: (tap) => switch (tap) {
          LockSsoStart(:final id) => onSso(id),
          LockSsoAgain() => onSsoAgain?.call(),
          LockSsoCancel() => onSsoCancel?.call(),
        },
        child: const SizedBox.expand(),
      ),
    );

    testWidgets('without a key: its button, no password', (tester) async {
      final asked = <String>[];
      await tester.pumpWidget(locked(keyHere: false, onSso: asked.add));
      await tester.pumpAndSettle();

      expect(find.byType(TextField), findsNothing);
      expect(find.text('Use the password'), findsNothing);
      await tester.tap(find.text('Continue with Microsoft Entra ID'));
      expect(asked, ['entra']);
    });

    testWidgets('with a key: the key, and its button instead', (tester) async {
      final asked = <String>[];
      await tester.pumpWidget(locked(keyHere: true, onSso: asked.add));
      await tester.pumpAndSettle();

      expect(find.text('Unlock with Touch ID'), findsWidgets);
      await tester.tap(find.text('Sign in with Microsoft Entra ID instead'));
      await tester.pumpAndSettle();
      expect(find.byType(TextField), findsNothing);
      await tester.tap(find.text('Continue with Microsoft Entra ID'));
      expect(asked, ['entra']);
    });

    testWidgets('another account at the IdP: the lock says so', (
      tester,
    ) async {
      await tester.pumpWidget(
        locked(
          keyHere: false,
          onSso: (_) {},
          sso: const SsoMethodData(
            id: 'entra',
            label: 'Microsoft Entra ID',
            icon: AppIcon.markMicrosoft,
            problem: SsoProblem.refused,
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(
        find.text(S.current.signInSsoRefused('plant', 'Microsoft Entra ID')),
        findsOneWidget,
      );
    });

    testWidgets('while the browser is open: a busy button that starts no '
        'second sign-in, Open the browser again and Cancel', (tester) async {
      final asked = <String>[];
      var again = 0;
      var cancelled = 0;
      // with a key here too: the waiting sign-in keeps its button
      await tester.pumpWidget(
        locked(
          keyHere: true,
          onSso: asked.add,
          onSsoAgain: () => again++,
          onSsoCancel: () => cancelled++,
          sso: const SsoMethodData(
            id: 'entra',
            label: 'Microsoft Entra ID',
            icon: AppIcon.markMicrosoft,
            busy: true,
            waiting: true,
            canReopen: true,
          ),
        ),
      );
      await tester.pump(const Duration(seconds: 1));

      expect(find.byType(ArcSpinner), findsOneWidget);
      expect(
        find.text(
          'Finish signing in with Microsoft Entra ID in your browser. '
          'Studio unlocks when the browser comes back.',
        ),
        findsOneWidget,
      );
      await tester.tap(find.text('Continue with Microsoft Entra ID'));
      expect(asked, isEmpty, reason: 'one sign-in at a time');

      await tester.tap(find.text('Open the browser again'));
      await tester.tap(find.text('Cancel'));
      expect((again, cancelled), (1, 1));
      expect(find.text('Log out'), findsOneWidget);
    });

    testWidgets('while it starts: busy, nothing to open yet, and Cancel '
        '(#269)', (tester) async {
      final asked = <String>[];
      var cancelled = 0;
      await tester.pumpWidget(
        locked(
          keyHere: false,
          onSso: asked.add,
          onSsoCancel: () => cancelled++,
          sso: const SsoMethodData(
            id: 'entra',
            label: 'Microsoft Entra ID',
            icon: AppIcon.markMicrosoft,
            busy: true,
          ),
        ),
      );
      await tester.pump(const Duration(seconds: 1));

      await tester.tap(find.text('Continue with Microsoft Entra ID'));
      expect(asked, isEmpty);
      expect(find.text('Open the browser again'), findsNothing);
      expect(
        find.text('Opening the sign-in page of Microsoft Entra ID…'),
        findsOneWidget,
      );
      await tester.tap(find.text('Cancel'));
      expect(cancelled, 1);
    });

    testWidgets('no address to open: Cancel alone', (tester) async {
      await tester.pumpWidget(
        locked(
          keyHere: false,
          onSso: (_) {},
          sso: const SsoMethodData(
            id: 'entra',
            label: 'Microsoft Entra ID',
            icon: AppIcon.markMicrosoft,
            busy: true,
            waiting: true,
          ),
        ),
      );
      await tester.pump(const Duration(seconds: 1));
      expect(find.text('Open the browser again'), findsNothing);
      expect(find.text('Cancel'), findsOneWidget);
    });
  });
}

class _Counter extends StatefulWidget {
  const _Counter();

  @override
  State<_Counter> createState() => _CounterState();
}

class _CounterState extends State<_Counter> {
  var _n = 0;

  @override
  Widget build(BuildContext context) => Column(
    children: [
      Text('supply_temp 21.6 °C · $_n'),
      TextButton(
        onPressed: () => setState(() => _n++),
        child: const Text('add'),
      ),
    ],
  );
}
