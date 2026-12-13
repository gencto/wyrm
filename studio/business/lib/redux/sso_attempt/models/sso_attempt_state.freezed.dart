// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'sso_attempt_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SsoAttemptState {

 String? get attempt; String? get methodId; SsoStep? get step; String? get url; SsoPurpose get purpose; LoginFailure? get failure; RefusalFacts? get facts;
/// Create a copy of SsoAttemptState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SsoAttemptStateCopyWith<SsoAttemptState> get copyWith => _$SsoAttemptStateCopyWithImpl<SsoAttemptState>(this as SsoAttemptState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SsoAttemptState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SsoAttemptState&&(identical(other.attempt, _this.attempt) || other.attempt == _this.attempt)&&(identical(other.methodId, _this.methodId) || other.methodId == _this.methodId)&&(identical(other.step, _this.step) || other.step == _this.step)&&(identical(other.url, _this.url) || other.url == _this.url)&&(identical(other.purpose, _this.purpose) || other.purpose == _this.purpose)&&(identical(other.failure, _this.failure) || other.failure == _this.failure)&&(identical(other.facts, _this.facts) || other.facts == _this.facts));
}


@override
int get hashCode {
  final _this = this as SsoAttemptState;
  return Object.hash(runtimeType,_this.attempt,_this.methodId,_this.step,_this.url,_this.purpose,_this.failure,_this.facts);
}

@override
String toString() {
  final _this = this as SsoAttemptState;
  return 'SsoAttemptState(attempt: ${_this.attempt}, methodId: ${_this.methodId}, step: ${_this.step}, url: ${_this.url}, purpose: ${_this.purpose}, failure: ${_this.failure}, facts: ${_this.facts})';
}


}

/// @nodoc
abstract mixin class $SsoAttemptStateCopyWith<$Res>  {
  factory $SsoAttemptStateCopyWith(SsoAttemptState value, $Res Function(SsoAttemptState) _then) = _$SsoAttemptStateCopyWithImpl;
@useResult
$Res call({
 String? attempt, String? methodId, SsoStep? step, String? url, SsoPurpose purpose, LoginFailure? failure, RefusalFacts? facts
});


$RefusalFactsCopyWith<$Res>? get facts;

}
/// @nodoc
class _$SsoAttemptStateCopyWithImpl<$Res>
    implements $SsoAttemptStateCopyWith<$Res> {
  _$SsoAttemptStateCopyWithImpl(this._self, this._then);

  final SsoAttemptState _self;
  final $Res Function(SsoAttemptState) _then;

/// Create a copy of SsoAttemptState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? attempt = freezed,Object? methodId = freezed,Object? step = freezed,Object? url = freezed,Object? purpose = null,Object? failure = freezed,Object? facts = freezed,}) {
  return _then(SsoAttemptState(
attempt: freezed == attempt ? _self.attempt : attempt // ignore: cast_nullable_to_non_nullable
as String?,methodId: freezed == methodId ? _self.methodId : methodId // ignore: cast_nullable_to_non_nullable
as String?,step: freezed == step ? _self.step : step // ignore: cast_nullable_to_non_nullable
as SsoStep?,url: freezed == url ? _self.url : url // ignore: cast_nullable_to_non_nullable
as String?,purpose: null == purpose ? _self.purpose : purpose // ignore: cast_nullable_to_non_nullable
as SsoPurpose,failure: freezed == failure ? _self.failure : failure // ignore: cast_nullable_to_non_nullable
as LoginFailure?,facts: freezed == facts ? _self.facts : facts // ignore: cast_nullable_to_non_nullable
as RefusalFacts?,
  ));
}
/// Create a copy of SsoAttemptState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$RefusalFactsCopyWith<$Res>? get facts {
    if (_self.facts == null) {
    return null;
  }

  return $RefusalFactsCopyWith<$Res>(_self.facts!, (value) {
    return _then(_self.copyWith(facts: value));
  });
}
}



/// @nodoc


class _SsoAttemptState implements SsoAttemptState {
  const _SsoAttemptState({this.attempt, this.methodId, this.step, this.url, this.purpose = SsoPurpose.login, this.failure, this.facts});
  

@override final  String? attempt;
@override final  String? methodId;
@override final  SsoStep? step;
@override final  String? url;
@override@JsonKey() final  SsoPurpose purpose;
@override final  LoginFailure? failure;
@override final  RefusalFacts? facts;

/// Create a copy of SsoAttemptState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SsoAttemptStateCopyWith<_SsoAttemptState> get copyWith => __$SsoAttemptStateCopyWithImpl<_SsoAttemptState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SsoAttemptState&&(identical(other.attempt, attempt) || other.attempt == attempt)&&(identical(other.methodId, methodId) || other.methodId == methodId)&&(identical(other.step, step) || other.step == step)&&(identical(other.url, url) || other.url == url)&&(identical(other.purpose, purpose) || other.purpose == purpose)&&(identical(other.failure, failure) || other.failure == failure)&&(identical(other.facts, facts) || other.facts == facts));
}


@override
int get hashCode {
    return Object.hash(runtimeType,attempt,methodId,step,url,purpose,failure,facts);
}

@override
String toString() {
    return 'SsoAttemptState(attempt: $attempt, methodId: $methodId, step: $step, url: $url, purpose: $purpose, failure: $failure, facts: $facts)';
}


}

/// @nodoc
abstract mixin class _$SsoAttemptStateCopyWith<$Res> implements $SsoAttemptStateCopyWith<$Res> {
  factory _$SsoAttemptStateCopyWith(_SsoAttemptState value, $Res Function(_SsoAttemptState) _then) = __$SsoAttemptStateCopyWithImpl;
@override @useResult
$Res call({
 String? attempt, String? methodId, SsoStep? step, String? url, SsoPurpose purpose, LoginFailure? failure, RefusalFacts? facts
});


@override $RefusalFactsCopyWith<$Res>? get facts;

}
/// @nodoc
class __$SsoAttemptStateCopyWithImpl<$Res>
    implements _$SsoAttemptStateCopyWith<$Res> {
  __$SsoAttemptStateCopyWithImpl(this._self, this._then);

  final _SsoAttemptState _self;
  final $Res Function(_SsoAttemptState) _then;

/// Create a copy of SsoAttemptState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? attempt = freezed,Object? methodId = freezed,Object? step = freezed,Object? url = freezed,Object? purpose = null,Object? failure = freezed,Object? facts = freezed,}) {
  return _then(_SsoAttemptState(
attempt: freezed == attempt ? _self.attempt : attempt // ignore: cast_nullable_to_non_nullable
as String?,methodId: freezed == methodId ? _self.methodId : methodId // ignore: cast_nullable_to_non_nullable
as String?,step: freezed == step ? _self.step : step // ignore: cast_nullable_to_non_nullable
as SsoStep?,url: freezed == url ? _self.url : url // ignore: cast_nullable_to_non_nullable
as String?,purpose: null == purpose ? _self.purpose : purpose // ignore: cast_nullable_to_non_nullable
as SsoPurpose,failure: freezed == failure ? _self.failure : failure // ignore: cast_nullable_to_non_nullable
as LoginFailure?,facts: freezed == facts ? _self.facts : facts // ignore: cast_nullable_to_non_nullable
as RefusalFacts?,
  ));
}

/// Create a copy of SsoAttemptState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$RefusalFactsCopyWith<$Res>? get facts {
    if (_self.facts == null) {
    return null;
  }

  return $RefusalFactsCopyWith<$Res>(_self.facts!, (value) {
    return _then(_self.copyWith(facts: value));
  });
}
}

// dart format on
