import 'dart:io';

import 'package:app/common/save_log_action.dart';
import 'package:app/mappers/assistant_mappers.dart';
import 'package:app/mappers/error_mappers.dart';
import 'package:business/wyrm/device_keys.dart';
import 'package:device_key/device_key.dart';
import 'package:flutter/widgets.dart' show Locale;
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:models/audit_entry.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/file_write_fault.dart';
import 'package:models/studio_error.dart';

/// Follow-ups of #137 (#142): the system's own text never reaches the
/// screen (F6), and a status below `0x20` is no refusal (refusal-status
/// rule, docs/links.md §1).
void main() {
  setUp(() => S.load(const Locale('en')));

  test('a device key the system did not make is said from its code, in '
      "Studio's words", () {
    expect(
      {for (final c in DeviceKeyErrorCode.values) c: deviceKeyHintOf(c)},
      {
        DeviceKeyErrorCode.cancelled: const ErrorHint.signCancelled(),
        DeviceKeyErrorCode.lockout: const ErrorHint.signLockedOut(),
        DeviceKeyErrorCode.unavailable: const ErrorHint.signUnavailable(),
        DeviceKeyErrorCode.failed: const ErrorHint.signFailed(),
      },
    );
    // the system's own words of a failed prompt are not shown
    expect(
      signHintOf(const SignFailed('NSOSStatusErrorDomain -25293')),
      const ErrorHint.signFailed(),
    );
    final said = const StudioError(
      kind: ErrorKind.studio,
      hint: ErrorHint.signFailed(),
    ).said.said;
    expect(said, contains(S.current.errSignFailed));
    expect(said, isNot(contains('NSOSStatus')));
  });

  test('a log not saved is said by a typed fault', () {
    expect(
      writeFaultOf(
        const FileSystemException('x', '/a', OSError('No space left', 28)),
      ),
      FileWriteFault.noRoom,
    );
    expect(
      writeFaultOf(
        const FileSystemException('x', '/a', OSError('Permission denied', 13)),
      ),
      FileWriteFault.noAccess,
    );
    expect(writeFaultOf(StateError('plugin')), FileWriteFault.failed);
  });

  test('an audit record is bad only for a status of the error group', () {
    AuditEntry at(int status) => AuditEntry(
      time: DateTime.utc(2026, 12),
      op: 'invoke',
      key: 'wy/central/downstream/modbus/~act/scan',
      who: 'user:admin',
      status: status,
    );
    expect(
      [
        for (final s in [0, 0x08, 0x10, 0x1F, 0x20, 0x27]) at(s).line.bad,
      ],
      [false, false, false, false, true, true],
    );
  });
}
