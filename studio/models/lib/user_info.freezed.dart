// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'user_info.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$UserInfo {

 String get name; IList<String> get roles; bool get disabled;/// Devices that can log in (ADR 0050), as `/api/users` counts them.
 int get devices;/// The company sign-in method the account comes from (ADR 0060): its
/// id, and its label while the gateway still has it. Null for a
/// local account.
 String? get company; String? get companyLabel;
/// Create a copy of UserInfo
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$UserInfoCopyWith<UserInfo> get copyWith => _$UserInfoCopyWithImpl<UserInfo>(this as UserInfo, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as UserInfo;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is UserInfo&&(identical(other.name, _this.name) || other.name == _this.name)&&const DeepCollectionEquality().equals(other.roles, _this.roles)&&(identical(other.disabled, _this.disabled) || other.disabled == _this.disabled)&&(identical(other.devices, _this.devices) || other.devices == _this.devices)&&(identical(other.company, _this.company) || other.company == _this.company)&&(identical(other.companyLabel, _this.companyLabel) || other.companyLabel == _this.companyLabel));
}


@override
int get hashCode {
  final _this = this as UserInfo;
  return Object.hash(runtimeType,_this.name,const DeepCollectionEquality().hash(_this.roles),_this.disabled,_this.devices,_this.company,_this.companyLabel);
}

@override
String toString() {
  final _this = this as UserInfo;
  return 'UserInfo(name: ${_this.name}, roles: ${_this.roles}, disabled: ${_this.disabled}, devices: ${_this.devices}, company: ${_this.company}, companyLabel: ${_this.companyLabel})';
}


}

/// @nodoc
abstract mixin class $UserInfoCopyWith<$Res>  {
  factory $UserInfoCopyWith(UserInfo value, $Res Function(UserInfo) _then) = _$UserInfoCopyWithImpl;
@useResult
$Res call({
 String name, IList<String> roles, bool disabled, int devices, String? company, String? companyLabel
});




}
/// @nodoc
class _$UserInfoCopyWithImpl<$Res>
    implements $UserInfoCopyWith<$Res> {
  _$UserInfoCopyWithImpl(this._self, this._then);

  final UserInfo _self;
  final $Res Function(UserInfo) _then;

/// Create a copy of UserInfo
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? roles = null,Object? disabled = null,Object? devices = null,Object? company = freezed,Object? companyLabel = freezed,}) {
  return _then(UserInfo(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as IList<String>,disabled: null == disabled ? _self.disabled : disabled // ignore: cast_nullable_to_non_nullable
as bool,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as int,company: freezed == company ? _self.company : company // ignore: cast_nullable_to_non_nullable
as String?,companyLabel: freezed == companyLabel ? _self.companyLabel : companyLabel // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _UserInfo implements UserInfo {
  const _UserInfo({required this.name, this.roles = const IListConst([]), this.disabled = false, this.devices = 0, this.company, this.companyLabel});
  

@override final  String name;
@override@JsonKey() final  IList<String> roles;
@override@JsonKey() final  bool disabled;
/// Devices that can log in (ADR 0050), as `/api/users` counts them.
@override@JsonKey() final  int devices;
/// The company sign-in method the account comes from (ADR 0060): its
/// id, and its label while the gateway still has it. Null for a
/// local account.
@override final  String? company;
@override final  String? companyLabel;

/// Create a copy of UserInfo
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$UserInfoCopyWith<_UserInfo> get copyWith => __$UserInfoCopyWithImpl<_UserInfo>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _UserInfo&&(identical(other.name, name) || other.name == name)&&const DeepCollectionEquality().equals(other.roles, roles)&&(identical(other.disabled, disabled) || other.disabled == disabled)&&(identical(other.devices, devices) || other.devices == devices)&&(identical(other.company, company) || other.company == company)&&(identical(other.companyLabel, companyLabel) || other.companyLabel == companyLabel));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,const DeepCollectionEquality().hash(roles),disabled,devices,company,companyLabel);
}

@override
String toString() {
    return 'UserInfo(name: $name, roles: $roles, disabled: $disabled, devices: $devices, company: $company, companyLabel: $companyLabel)';
}


}

/// @nodoc
abstract mixin class _$UserInfoCopyWith<$Res> implements $UserInfoCopyWith<$Res> {
  factory _$UserInfoCopyWith(_UserInfo value, $Res Function(_UserInfo) _then) = __$UserInfoCopyWithImpl;
@override @useResult
$Res call({
 String name, IList<String> roles, bool disabled, int devices, String? company, String? companyLabel
});




}
/// @nodoc
class __$UserInfoCopyWithImpl<$Res>
    implements _$UserInfoCopyWith<$Res> {
  __$UserInfoCopyWithImpl(this._self, this._then);

  final _UserInfo _self;
  final $Res Function(_UserInfo) _then;

/// Create a copy of UserInfo
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? roles = null,Object? disabled = null,Object? devices = null,Object? company = freezed,Object? companyLabel = freezed,}) {
  return _then(_UserInfo(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as IList<String>,disabled: null == disabled ? _self.disabled : disabled // ignore: cast_nullable_to_non_nullable
as bool,devices: null == devices ? _self.devices : devices // ignore: cast_nullable_to_non_nullable
as int,company: freezed == company ? _self.company : company // ignore: cast_nullable_to_non_nullable
as String?,companyLabel: freezed == companyLabel ? _self.companyLabel : companyLabel // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
