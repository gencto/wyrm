import 'package:app/mappers/rights_mappers.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/apply_refusal.dart';
import 'package:models/call_refusal.dart';
import 'package:ui/models/broker_said.dart';
import 'package:ui/overlays/review_panel.dart';
import 'package:wyrm_client/wyrm_client.dart';

void main() {
  String title(String key, String action) => 'Import';

  test('a refusal of the broker keeps its status', () {
    expect(
      ApplyRefusal.refused(
        CallRefusal(
          status: StatusCode.of(Status.permissionDenied),
          message: 'no',
          key: 'wy/p/a',
        ),
      ).shown(title),
      const ReviewRefusalVm.broker(
        BrokerSaidVm(status: 'permission_denied', message: 'no', key: 'wy/p/a'),
      ),
    );
  });

  test('an action that said no is shown by its title and its own words, '
      'with no status', () {
    expect(
      const ApplyRefusal.said(
        key: 'wy/p/dev',
        action: 'import',
        message: 'point t1 is there already',
      ).shown(title),
      const ReviewRefusalVm.action(
        'Import',
        BrokerSaidVm(message: 'point t1 is there already', key: 'wy/p/dev'),
      ),
    );
  });
}
