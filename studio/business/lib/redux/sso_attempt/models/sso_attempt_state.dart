import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/login_failure.dart';
import 'package:models/sso_step.dart';
import 'package:wyrm_client/wyrm_client.dart';

part 'sso_attempt_state.freezed.dart';

@freezed
abstract class SsoAttemptState with _$SsoAttemptState {
  const factory SsoAttemptState({
    String? attempt,
    String? methodId,
    SsoStep? step,
    String? url,
    @Default(SsoPurpose.login) SsoPurpose purpose,
    LoginFailure? failure,
    RefusalFacts? facts,
  }) = _SsoAttemptState;
}
