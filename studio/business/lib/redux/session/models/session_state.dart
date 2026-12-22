import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/sign_in_method.dart';
import 'package:wyrm_client/wyrm_client.dart';

part 'session_state.freezed.dart';

@freezed
abstract class SessionState with _$SessionState {
  const factory SessionState({
    String? token,
    @Default(IListConst([])) IList<SignInMethod> signInMethods,
    @Default(LocalAccess.on) LocalAccess localMode,
    @Default(IMapConst({})) IMap<String, String> lastKind,
    @Default(false) bool noRole,
    String? account,
    String? accountMethod,
    @Default(IListConst([])) IList<String> groups,
    AccessAsk? access,
    @Default(false) bool accessFailed,
  }) = _SessionState;
}
