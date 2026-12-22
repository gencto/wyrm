// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'sign_in_method.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SignInMethod {

/// The method's id on the gateway: what a log-in names.
 String get id; SignInMethodKind get kind;/// The administrator's name for it (`Microsoft`, `Plant directory`).
 String get label;/// The mark drawn beside the label.
 SignInMark get mark;/// Every how many days a device key of this method's people needs a
/// full sign-in; null when the gateway does not say (one older than
/// `reauth_days` in `/api/info`).
 int? get reauthDays;
/// Create a copy of SignInMethod
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SignInMethodCopyWith<SignInMethod> get copyWith => _$SignInMethodCopyWithImpl<SignInMethod>(this as SignInMethod, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SignInMethod;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SignInMethod&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.kind, _this.kind) || other.kind == _this.kind)&&(identical(other.label, _this.label) || other.label == _this.label)&&(identical(other.mark, _this.mark) || other.mark == _this.mark)&&(identical(other.reauthDays, _this.reauthDays) || other.reauthDays == _this.reauthDays));
}


@override
int get hashCode {
  final _this = this as SignInMethod;
  return Object.hash(runtimeType,_this.id,_this.kind,_this.label,_this.mark,_this.reauthDays);
}

@override
String toString() {
  final _this = this as SignInMethod;
  return 'SignInMethod(id: ${_this.id}, kind: ${_this.kind}, label: ${_this.label}, mark: ${_this.mark}, reauthDays: ${_this.reauthDays})';
}


}

/// @nodoc
abstract mixin class $SignInMethodCopyWith<$Res>  {
  factory $SignInMethodCopyWith(SignInMethod value, $Res Function(SignInMethod) _then) = _$SignInMethodCopyWithImpl;
@useResult
$Res call({
 String id, SignInMethodKind kind, String label, SignInMark mark, int? reauthDays
});




}
/// @nodoc
class _$SignInMethodCopyWithImpl<$Res>
    implements $SignInMethodCopyWith<$Res> {
  _$SignInMethodCopyWithImpl(this._self, this._then);

  final SignInMethod _self;
  final $Res Function(SignInMethod) _then;

/// Create a copy of SignInMethod
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? kind = null,Object? label = null,Object? mark = null,Object? reauthDays = freezed,}) {
  return _then(SignInMethod(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,kind: null == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as SignInMethodKind,label: null == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String,mark: null == mark ? _self.mark : mark // ignore: cast_nullable_to_non_nullable
as SignInMark,reauthDays: freezed == reauthDays ? _self.reauthDays : reauthDays // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}

}



/// @nodoc


class _SignInMethod implements SignInMethod {
  const _SignInMethod({required this.id, required this.kind, required this.label, required this.mark, this.reauthDays});
  

/// The method's id on the gateway: what a log-in names.
@override final  String id;
@override final  SignInMethodKind kind;
/// The administrator's name for it (`Microsoft`, `Plant directory`).
@override final  String label;
/// The mark drawn beside the label.
@override final  SignInMark mark;
/// Every how many days a device key of this method's people needs a
/// full sign-in; null when the gateway does not say (one older than
/// `reauth_days` in `/api/info`).
@override final  int? reauthDays;

/// Create a copy of SignInMethod
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SignInMethodCopyWith<_SignInMethod> get copyWith => __$SignInMethodCopyWithImpl<_SignInMethod>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SignInMethod&&(identical(other.id, id) || other.id == id)&&(identical(other.kind, kind) || other.kind == kind)&&(identical(other.label, label) || other.label == label)&&(identical(other.mark, mark) || other.mark == mark)&&(identical(other.reauthDays, reauthDays) || other.reauthDays == reauthDays));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,kind,label,mark,reauthDays);
}

@override
String toString() {
    return 'SignInMethod(id: $id, kind: $kind, label: $label, mark: $mark, reauthDays: $reauthDays)';
}


}

/// @nodoc
abstract mixin class _$SignInMethodCopyWith<$Res> implements $SignInMethodCopyWith<$Res> {
  factory _$SignInMethodCopyWith(_SignInMethod value, $Res Function(_SignInMethod) _then) = __$SignInMethodCopyWithImpl;
@override @useResult
$Res call({
 String id, SignInMethodKind kind, String label, SignInMark mark, int? reauthDays
});




}
/// @nodoc
class __$SignInMethodCopyWithImpl<$Res>
    implements _$SignInMethodCopyWith<$Res> {
  __$SignInMethodCopyWithImpl(this._self, this._then);

  final _SignInMethod _self;
  final $Res Function(_SignInMethod) _then;

/// Create a copy of SignInMethod
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? kind = null,Object? label = null,Object? mark = null,Object? reauthDays = freezed,}) {
  return _then(_SignInMethod(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,kind: null == kind ? _self.kind : kind // ignore: cast_nullable_to_non_nullable
as SignInMethodKind,label: null == label ? _self.label : label // ignore: cast_nullable_to_non_nullable
as String,mark: null == mark ? _self.mark : mark // ignore: cast_nullable_to_non_nullable
as SignInMark,reauthDays: freezed == reauthDays ? _self.reauthDays : reauthDays // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

// dart format on
