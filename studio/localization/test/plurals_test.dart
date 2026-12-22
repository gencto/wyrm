import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';

/// Every text with a number of days, for [n] days (#269).
Map<String, String> _days(int n) {
  final s = S.current;
  return {
    'bakWhereComputerNote': s.bakWhereComputerNote(n),
    'bakWhereBrokerNote': s.bakWhereBrokerNote(n),
    'bakCardNote': s.bakCardNote(n),
    'unlockFactPassword': s.unlockFactPassword('plant', n),
    'unlockDueTitle': s.unlockDueTitle('plant', n),
    'unlockDueText': s.unlockDueText(n, 'Touch ID'),
    'securityDue': s.securityDue(n),
    'signInRecheck': s.signInRecheck(8, n),
    'signInTimeout': s.signInTimeout(5, n),
    'securityPolicyPassword': s.securityPolicyPassword(n),
    'securityPolicySignIn': s.securityPolicySignIn('CORP', n),
    'unlockFactSignIn': s.unlockFactSignIn('plant', 'CORP', n),
    'unlockDueCompanyDaysTitle': s.unlockDueCompanyDaysTitle(
      'plant',
      'CORP',
      n,
    ),
    'unlockDueSsoDaysNext': s.unlockDueSsoDaysNext(n, 'CORP', 'Touch ID'),
    'unlockDueDirDaysNext': s.unlockDueDirDaysNext(n, 'CORP', 'Touch ID'),
  };
}

void main() {
  test('English: one day, and more', () async {
    await S.load(const Locale('en'));
    for (final MapEntry(:key, :value) in _days(1).entries) {
      expect(value, isNot(contains('days')), reason: key);
      expect(value, contains('day'), reason: key);
    }
    for (final MapEntry(:key, :value) in _days(2).entries) {
      expect(value, contains('2 days'), reason: key);
    }
    expect(
      S.current.unlockDueTitle('plant', 1),
      'plant asks for the password every day',
    );
    expect(
      S.current.unlockDueText(1, 'Touch ID'),
      'It was 1 day since the last password here. '
      'Touch ID works again after this login.',
    );
  });

  test('Ukrainian: the noun agrees with the number, also with 21', () async {
    await S.load(const Locale('uk'));
    addTearDown(() => S.load(const Locale('en')));
    for (final (n, noun) in [
      (1, 'день'),
      (2, 'дні'),
      (5, 'днів'),
      (11, 'днів'),
      (21, 'день'),
      (22, 'дні'),
      (30, 'днів'),
    ]) {
      for (final MapEntry(:key, :value) in _days(n).entries) {
        expect(
          value,
          matches(RegExp('(^|\\s)$n $noun([\\s.,]|\$)')),
          reason: '$key of $n',
        );
      }
    }
  });

  test('Ukrainian: 21 of a thing is not told as 1', () async {
    await S.load(const Locale('uk'));
    addTearDown(() => S.load(const Locale('en')));
    expect(S.current.portsCount(21), '21 порт');
    expect(S.current.inputsCount(21), '21 вхід');
    expect(S.current.applyChanges(21), 'Застосувати 21 зміну');
  });
}
