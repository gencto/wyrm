import 'dart:async';

import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';

/// [body] as a test body on a clock the test owns: its timers and waits
/// (`Future.delayed`) run in fake time, a millisecond at a step, until it
/// ends. A test of timers that waits on the real clock counts on how busy
/// the machine is; this one does not.
void Function() onFakeClock(Future<void> Function() body) =>
    () => fakeAsync((time) {
      Object? error;
      StackTrace? trace;
      var done = false;
      unawaited(
        body().then<void>(
          (_) => done = true,
          onError: (Object e, StackTrace s) {
            error = e;
            trace = s;
            done = true;
          },
        ),
      );
      // A minute of fake time is far more than any of these tests waits.
      for (var i = 0; !done && i < 60000; i++) {
        time.elapse(const Duration(milliseconds: 1));
      }
      if (error case final e?) {
        Error.throwWithStackTrace(e, trace ?? StackTrace.current);
      }
      expect(done, isTrue, reason: 'the test body never ended');
    });
