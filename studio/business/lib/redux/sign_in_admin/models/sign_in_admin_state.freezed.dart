// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'sign_in_admin_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SignInAdminState {

 IList<SignInMethodRecord> get methods; String? get selected; LocalMode get local; bool get localSet; SignInTestResult? get test; String? get testOf; SsoTest? get ssoTest; IList<AccessRequest> get requests; GatewayUserDetail? get person; bool get loaded;
/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInAdminStateCopyWith<SignInAdminState> get copyWith => _$SignInAdminStateCopyWithImpl<SignInAdminState>(this as SignInAdminState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInAdminState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInAdminState&&const DeepCollectionEquality().equals(other.methods, _this.methods)&&(identical(other.selected, _this.selected) || other.selected == _this.selected)&&(identical(other.local, _this.local) || other.local == _this.local)&&(identical(other.localSet, _this.localSet) || other.localSet == _this.localSet)&&(identical(other.test, _this.test) || other.test == _this.test)&&(identical(other.testOf, _this.testOf) || other.testOf == _this.testOf)&&(identical(other.ssoTest, _this.ssoTest) || other.ssoTest == _this.ssoTest)&&const DeepCollectionEquality().equals(other.requests, _this.requests)&&(identical(other.person, _this.person) || other.person == _this.person)&&(identical(other.loaded, _this.loaded) || other.loaded == _this.loaded));
}


@override
int get hashCode {
  final _this = this as SignInAdminState;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.methods),_this.selected,_this.local,_this.localSet,_this.test,_this.testOf,_this.ssoTest,const DeepCollectionEquality().hash(_this.requests),_this.person,_this.loaded);
}

@override
String toString() {
  final _this = this as SignInAdminState;
  return 'SignInAdminState(methods: ${_this.methods}, selected: ${_this.selected}, local: ${_this.local}, localSet: ${_this.localSet}, test: ${_this.test}, testOf: ${_this.testOf}, ssoTest: ${_this.ssoTest}, requests: ${_this.requests}, person: ${_this.person}, loaded: ${_this.loaded})';
}


}

/// @nodoc
abstract mixin class $SignInAdminStateCopyWith<$Res>  {
  factory $SignInAdminStateCopyWith(SignInAdminState value, $Res Function(SignInAdminState) _then) = _$SignInAdminStateCopyWithImpl;
@useResult
$Res call({
 IList<SignInMethodRecord> methods, String? selected, LocalMode local, bool localSet, SignInTestResult? test, String? testOf, SsoTest? ssoTest, IList<AccessRequest> requests, GatewayUserDetail? person, bool loaded
});


$SignInTestResultCopyWith<$Res>? get test;$SsoTestCopyWith<$Res>? get ssoTest;$GatewayUserDetailCopyWith<$Res>? get person;

}
/// @nodoc
class _$SignInAdminStateCopyWithImpl<$Res>
    implements $SignInAdminStateCopyWith<$Res> {
  _$SignInAdminStateCopyWithImpl(this._self, this._then);

  final SignInAdminState _self;
  final $Res Function(SignInAdminState) _then;

/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? methods = null,Object? selected = freezed,Object? local = null,Object? localSet = null,Object? test = freezed,Object? testOf = freezed,Object? ssoTest = freezed,Object? requests = null,Object? person = freezed,Object? loaded = null,}) {
  return _then(SignInAdminState(
methods: null == methods ? _self.methods : methods // ignore: cast_nullable_to_non_nullable
as IList<SignInMethodRecord>,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,local: null == local ? _self.local : local // ignore: cast_nullable_to_non_nullable
as LocalMode,localSet: null == localSet ? _self.localSet : localSet // ignore: cast_nullable_to_non_nullable
as bool,test: freezed == test ? _self.test : test // ignore: cast_nullable_to_non_nullable
as SignInTestResult?,testOf: freezed == testOf ? _self.testOf : testOf // ignore: cast_nullable_to_non_nullable
as String?,ssoTest: freezed == ssoTest ? _self.ssoTest : ssoTest // ignore: cast_nullable_to_non_nullable
as SsoTest?,requests: null == requests ? _self.requests : requests // ignore: cast_nullable_to_non_nullable
as IList<AccessRequest>,person: freezed == person ? _self.person : person // ignore: cast_nullable_to_non_nullable
as GatewayUserDetail?,loaded: null == loaded ? _self.loaded : loaded // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}
/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SignInTestResultCopyWith<$Res>? get test {
    if (_self.test == null) {
    return null;
  }

  return $SignInTestResultCopyWith<$Res>(_self.test!, (value) {
    return _then(_self.copyWith(test: value));
  });
}/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SsoTestCopyWith<$Res>? get ssoTest {
    if (_self.ssoTest == null) {
    return null;
  }

  return $SsoTestCopyWith<$Res>(_self.ssoTest!, (value) {
    return _then(_self.copyWith(ssoTest: value));
  });
}/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$GatewayUserDetailCopyWith<$Res>? get person {
    if (_self.person == null) {
    return null;
  }

  return $GatewayUserDetailCopyWith<$Res>(_self.person!, (value) {
    return _then(_self.copyWith(person: value));
  });
}
}



/// @nodoc


class _SignInAdminState implements SignInAdminState {
  const _SignInAdminState({this.methods = const IListConst([]), this.selected, this.local = LocalMode.on, this.localSet = false, this.test, this.testOf, this.ssoTest, this.requests = const IListConst([]), this.person, this.loaded = false});
  

@override@JsonKey() final  IList<SignInMethodRecord> methods;
@override final  String? selected;
@override@JsonKey() final  LocalMode local;
@override@JsonKey() final  bool localSet;
@override final  SignInTestResult? test;
@override final  String? testOf;
@override final  SsoTest? ssoTest;
@override@JsonKey() final  IList<AccessRequest> requests;
@override final  GatewayUserDetail? person;
@override@JsonKey() final  bool loaded;

/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SignInAdminStateCopyWith<_SignInAdminState> get copyWith => __$SignInAdminStateCopyWithImpl<_SignInAdminState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SignInAdminState&&const DeepCollectionEquality().equals(other.methods, methods)&&(identical(other.selected, selected) || other.selected == selected)&&(identical(other.local, local) || other.local == local)&&(identical(other.localSet, localSet) || other.localSet == localSet)&&(identical(other.test, test) || other.test == test)&&(identical(other.testOf, testOf) || other.testOf == testOf)&&(identical(other.ssoTest, ssoTest) || other.ssoTest == ssoTest)&&const DeepCollectionEquality().equals(other.requests, requests)&&(identical(other.person, person) || other.person == person)&&(identical(other.loaded, loaded) || other.loaded == loaded));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(methods),selected,local,localSet,test,testOf,ssoTest,const DeepCollectionEquality().hash(requests),person,loaded);
}

@override
String toString() {
    return 'SignInAdminState(methods: $methods, selected: $selected, local: $local, localSet: $localSet, test: $test, testOf: $testOf, ssoTest: $ssoTest, requests: $requests, person: $person, loaded: $loaded)';
}


}

/// @nodoc
abstract mixin class _$SignInAdminStateCopyWith<$Res> implements $SignInAdminStateCopyWith<$Res> {
  factory _$SignInAdminStateCopyWith(_SignInAdminState value, $Res Function(_SignInAdminState) _then) = __$SignInAdminStateCopyWithImpl;
@override @useResult
$Res call({
 IList<SignInMethodRecord> methods, String? selected, LocalMode local, bool localSet, SignInTestResult? test, String? testOf, SsoTest? ssoTest, IList<AccessRequest> requests, GatewayUserDetail? person, bool loaded
});


@override $SignInTestResultCopyWith<$Res>? get test;@override $SsoTestCopyWith<$Res>? get ssoTest;@override $GatewayUserDetailCopyWith<$Res>? get person;

}
/// @nodoc
class __$SignInAdminStateCopyWithImpl<$Res>
    implements _$SignInAdminStateCopyWith<$Res> {
  __$SignInAdminStateCopyWithImpl(this._self, this._then);

  final _SignInAdminState _self;
  final $Res Function(_SignInAdminState) _then;

/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? methods = null,Object? selected = freezed,Object? local = null,Object? localSet = null,Object? test = freezed,Object? testOf = freezed,Object? ssoTest = freezed,Object? requests = null,Object? person = freezed,Object? loaded = null,}) {
  return _then(_SignInAdminState(
methods: null == methods ? _self.methods : methods // ignore: cast_nullable_to_non_nullable
as IList<SignInMethodRecord>,selected: freezed == selected ? _self.selected : selected // ignore: cast_nullable_to_non_nullable
as String?,local: null == local ? _self.local : local // ignore: cast_nullable_to_non_nullable
as LocalMode,localSet: null == localSet ? _self.localSet : localSet // ignore: cast_nullable_to_non_nullable
as bool,test: freezed == test ? _self.test : test // ignore: cast_nullable_to_non_nullable
as SignInTestResult?,testOf: freezed == testOf ? _self.testOf : testOf // ignore: cast_nullable_to_non_nullable
as String?,ssoTest: freezed == ssoTest ? _self.ssoTest : ssoTest // ignore: cast_nullable_to_non_nullable
as SsoTest?,requests: null == requests ? _self.requests : requests // ignore: cast_nullable_to_non_nullable
as IList<AccessRequest>,person: freezed == person ? _self.person : person // ignore: cast_nullable_to_non_nullable
as GatewayUserDetail?,loaded: null == loaded ? _self.loaded : loaded // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SignInTestResultCopyWith<$Res>? get test {
    if (_self.test == null) {
    return null;
  }

  return $SignInTestResultCopyWith<$Res>(_self.test!, (value) {
    return _then(_self.copyWith(test: value));
  });
}/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SsoTestCopyWith<$Res>? get ssoTest {
    if (_self.ssoTest == null) {
    return null;
  }

  return $SsoTestCopyWith<$Res>(_self.ssoTest!, (value) {
    return _then(_self.copyWith(ssoTest: value));
  });
}/// Create a copy of SignInAdminState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$GatewayUserDetailCopyWith<$Res>? get person {
    if (_self.person == null) {
    return null;
  }

  return $GatewayUserDetailCopyWith<$Res>(_self.person!, (value) {
    return _then(_self.copyWith(person: value));
  });
}
}

// dart format on
