import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/models/broker_said.dart';
import 'package:ui/overlays/review_panel.dart';

/// Why an apply stopped, as the review drawer says it: a refusal of the
/// broker by its status, an action's own "no" in the action's words (it
/// has no status, and none is made up).
void main() {
  test('the words of a refused apply, en and uk', () async {
    await S.load(const Locale('en'));
    const broker = ReviewRefusalVm.broker(
      BrokerSaidVm(status: 'permission_denied', message: 'no', key: 'wy/p/a'),
    );
    expect(
      broker.title,
      'The broker refused a change; the ones after it were not applied.',
    );
    expect(broker.detail, 'wy/p/a: permission_denied: no');

    const action = ReviewRefusalVm.action(
      'Import',
      BrokerSaidVm(message: 'point t1 is there already', key: 'wy/p/dev'),
    );
    expect(
      action.title,
      'Import did not succeed; the changes after it were not applied.',
    );
    expect(action.detail, 'wy/p/dev: point t1 is there already');
    expect(action.detail, isNot(contains('internal_error')));

    // an action that said no and nothing more: the key alone, no dangling
    // colon
    expect(
      const ReviewRefusalVm.action(
        'Import',
        BrokerSaidVm(message: '', key: 'wy/p/dev'),
      ).detail,
      'wy/p/dev',
    );

    await S.load(const Locale('uk'));
    addTearDown(() => S.load(const Locale('en')));
    expect(action.title, startsWith('Import: дія не вдалася'));
    // the action's words are data: as they came
    expect(action.detail, 'wy/p/dev: point t1 is there already');
  });
}
