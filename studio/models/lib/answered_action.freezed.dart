// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'answered_action.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$AnsweredAction {

 String get key; String get action;
/// Create a copy of AnsweredAction
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AnsweredActionCopyWith<AnsweredAction> get copyWith => _$AnsweredActionCopyWithImpl<AnsweredAction>(this as AnsweredAction, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AnsweredAction;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AnsweredAction&&(identical(other.key, _this.key) || other.key == _this.key)&&(identical(other.action, _this.action) || other.action == _this.action));
}


@override
int get hashCode {
  final _this = this as AnsweredAction;
  return Object.hash(runtimeType,_this.key,_this.action);
}

@override
String toString() {
  final _this = this as AnsweredAction;
  return 'AnsweredAction(key: ${_this.key}, action: ${_this.action})';
}


}

/// @nodoc
abstract mixin class $AnsweredActionCopyWith<$Res>  {
  factory $AnsweredActionCopyWith(AnsweredAction value, $Res Function(AnsweredAction) _then) = _$AnsweredActionCopyWithImpl;
@useResult
$Res call({
 String key, String action
});




}
/// @nodoc
class _$AnsweredActionCopyWithImpl<$Res>
    implements $AnsweredActionCopyWith<$Res> {
  _$AnsweredActionCopyWithImpl(this._self, this._then);

  final AnsweredAction _self;
  final $Res Function(AnsweredAction) _then;

/// Create a copy of AnsweredAction
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? key = null,Object? action = null,}) {
  return _then(AnsweredAction(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,action: null == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}



/// @nodoc


class _AnsweredAction implements AnsweredAction {
  const _AnsweredAction({required this.key, required this.action});
  

@override final  String key;
@override final  String action;

/// Create a copy of AnsweredAction
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AnsweredActionCopyWith<_AnsweredAction> get copyWith => __$AnsweredActionCopyWithImpl<_AnsweredAction>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AnsweredAction&&(identical(other.key, key) || other.key == key)&&(identical(other.action, action) || other.action == action));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key,action);
}

@override
String toString() {
    return 'AnsweredAction(key: $key, action: $action)';
}


}

/// @nodoc
abstract mixin class _$AnsweredActionCopyWith<$Res> implements $AnsweredActionCopyWith<$Res> {
  factory _$AnsweredActionCopyWith(_AnsweredAction value, $Res Function(_AnsweredAction) _then) = __$AnsweredActionCopyWithImpl;
@override @useResult
$Res call({
 String key, String action
});




}
/// @nodoc
class __$AnsweredActionCopyWithImpl<$Res>
    implements _$AnsweredActionCopyWith<$Res> {
  __$AnsweredActionCopyWithImpl(this._self, this._then);

  final _AnsweredAction _self;
  final $Res Function(_AnsweredAction) _then;

/// Create a copy of AnsweredAction
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = null,Object? action = null,}) {
  return _then(_AnsweredAction(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,action: null == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
