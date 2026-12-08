import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_client/wyrm_client.dart';

part 'sign_in_admin_state.freezed.dart';

@freezed
abstract class SignInAdminState with _$SignInAdminState {
  const factory SignInAdminState({
    @Default(IListConst([])) IList<SignInMethodRecord> methods,
    String? selected,
    @Default(LocalMode.on) LocalMode local,
    @Default(false) bool localSet,
    SignInTestResult? test,
    String? testOf,
    SsoTest? ssoTest,
    @Default(IListConst([])) IList<AccessRequest> requests,
    GatewayUserDetail? person,
    @Default(false) bool loaded,
  }) = _SignInAdminState;
}
