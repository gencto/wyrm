import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/known_broker.dart';
import 'package:models/login_failure.dart';
import 'package:models/preload_step.dart';
import 'package:wyrm_client/wyrm_client.dart';

part 'login_state.freezed.dart';

@freezed
abstract class LoginState with _$LoginState {
  const factory LoginState({
    String? password,
    String? gateway,
    String? user,
    @Default(0) int step,
    @Default(IListConst([])) IList<String> recent,
    @Default(IMapConst({})) IMap<String, int> probes,
    @Default(true) bool remember,
    LoginFailure? failure,
    AnswerFault? reason,
    @Default(0) int preload,
    @Default(IListConst([])) IList<int> preloadLate,
    RefusalFacts? refusal,
    String? method,
    @Default(IListConst(PreloadStep.values)) IList<PreloadStep> preloadSteps,
    @Default(IMapConst({})) IMap<String, AccessTokenAsk> accessAsks,
    @Default(false) bool choosing,
    @Default(IMapConst({})) IMap<String, KnownBroker> known,
    @Default(IMapConst({})) IMap<String, AnswerFault> faults,
  }) = _LoginState;
}
