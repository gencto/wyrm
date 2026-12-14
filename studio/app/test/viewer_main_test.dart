import 'package:app/viewer_main.dart';
import 'package:business/wyrm/views/viewer_handoff.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewaySession;

void main() {
  test("the project id is the segment after /viewer of the page's address", () {
    String? of(String path) => viewerProjectOf(Uri.parse('http://h:1$path'));
    expect(of('/viewer/boiler'), 'boiler');
    expect(of('/viewer/boiler/page2'), 'boiler');
    expect(of('/viewer/'), isNull);
    expect(of('/viewer'), isNull);
    expect(of('/other/boiler'), isNull);
  });

  test("the viewer speaks the browser's language when Studio has it", () {
    expect(viewerLocaleOf('uk', ['en', 'uk']), 'uk');
    expect(viewerLocaleOf('de', ['en', 'uk']), 'en');
  });

  test('the session kept over a reload reads back; anything else does not', () {
    const held = GatewaySession(session: 's-1', exp: 1800000000);
    expect(heldSessionOf(heldSessionText(held)), held);
    expect(heldSessionOf(null), isNull);
    expect(heldSessionOf('not json'), isNull);
    expect(heldSessionOf('{"session":"","exp":1}'), isNull);
    expect(heldSessionOf('{"session":5}'), isNull);
  });
}
