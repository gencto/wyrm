import 'package:app/viewer_main.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test("the project id is the segment after /viewer of the page's address", () {
    String? of(String path) => viewerProjectOf(Uri.parse('http://h:1$path'));
    expect(of('/viewer/boiler'), 'boiler');
    expect(of('/viewer/boiler/page2'), 'boiler');
    expect(of('/viewer/'), isNull);
    expect(of('/viewer'), isNull);
    expect(of('/other/boiler'), isNull);
  });
}
