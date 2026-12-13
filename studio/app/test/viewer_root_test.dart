import 'package:app/common/viewer_root.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('the packed viewer is in the bundle on macOS, in data elsewhere', () {
    expect(
      packedViewerRoot(
        '/Applications/WYRM Studio.app/Contents/MacOS/app',
        macos: true,
      ),
      '/Applications/WYRM Studio.app/Contents/Resources/viewer',
    );
    expect(
      packedViewerRoot('/opt/studio/app', macos: false),
      '/opt/studio/data/viewer',
    );
  });
}
