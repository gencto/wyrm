// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'apply_refusal.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ApplyRefusal {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ApplyRefusal);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'ApplyRefusal()';
}


}

/// @nodoc
class $ApplyRefusalCopyWith<$Res>  {
$ApplyRefusalCopyWith(ApplyRefusal _, $Res Function(ApplyRefusal) __);
}



/// @nodoc


class ApplyRefusalRefused implements ApplyRefusal {
  const ApplyRefusalRefused(this.refusal);
  

 final  CallRefusal refusal;

/// Create a copy of ApplyRefusal
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ApplyRefusalRefusedCopyWith<ApplyRefusalRefused> get copyWith => _$ApplyRefusalRefusedCopyWithImpl<ApplyRefusalRefused>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ApplyRefusalRefused&&(identical(other.refusal, refusal) || other.refusal == refusal));
}


@override
int get hashCode {
    return Object.hash(runtimeType,refusal);
}

@override
String toString() {
    return 'ApplyRefusal.refused(refusal: $refusal)';
}


}

/// @nodoc
abstract mixin class $ApplyRefusalRefusedCopyWith<$Res> implements $ApplyRefusalCopyWith<$Res> {
  factory $ApplyRefusalRefusedCopyWith(ApplyRefusalRefused value, $Res Function(ApplyRefusalRefused) _then) = _$ApplyRefusalRefusedCopyWithImpl;
@useResult
$Res call({
 CallRefusal refusal
});


$CallRefusalCopyWith<$Res> get refusal;

}
/// @nodoc
class _$ApplyRefusalRefusedCopyWithImpl<$Res>
    implements $ApplyRefusalRefusedCopyWith<$Res> {
  _$ApplyRefusalRefusedCopyWithImpl(this._self, this._then);

  final ApplyRefusalRefused _self;
  final $Res Function(ApplyRefusalRefused) _then;

/// Create a copy of ApplyRefusal
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? refusal = null,}) {
  return _then(ApplyRefusalRefused(
null == refusal ? _self.refusal : refusal // ignore: cast_nullable_to_non_nullable
as CallRefusal,
  ));
}

/// Create a copy of ApplyRefusal
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$CallRefusalCopyWith<$Res> get refusal {
  
  return $CallRefusalCopyWith<$Res>(_self.refusal, (value) {
    return _then(_self.copyWith(refusal: value));
  });
}
}

/// @nodoc


class ApplyRefusalSaid implements ApplyRefusal {
  const ApplyRefusalSaid({required this.key, required this.action, this.message = ''});
  

 final  String key;
 final  String action;
@JsonKey() final  String message;

/// Create a copy of ApplyRefusal
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ApplyRefusalSaidCopyWith<ApplyRefusalSaid> get copyWith => _$ApplyRefusalSaidCopyWithImpl<ApplyRefusalSaid>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ApplyRefusalSaid&&(identical(other.key, key) || other.key == key)&&(identical(other.action, action) || other.action == action)&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key,action,message);
}

@override
String toString() {
    return 'ApplyRefusal.said(key: $key, action: $action, message: $message)';
}


}

/// @nodoc
abstract mixin class $ApplyRefusalSaidCopyWith<$Res> implements $ApplyRefusalCopyWith<$Res> {
  factory $ApplyRefusalSaidCopyWith(ApplyRefusalSaid value, $Res Function(ApplyRefusalSaid) _then) = _$ApplyRefusalSaidCopyWithImpl;
@useResult
$Res call({
 String key, String action, String message
});




}
/// @nodoc
class _$ApplyRefusalSaidCopyWithImpl<$Res>
    implements $ApplyRefusalSaidCopyWith<$Res> {
  _$ApplyRefusalSaidCopyWithImpl(this._self, this._then);

  final ApplyRefusalSaid _self;
  final $Res Function(ApplyRefusalSaid) _then;

/// Create a copy of ApplyRefusal
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? key = null,Object? action = null,Object? message = null,}) {
  return _then(ApplyRefusalSaid(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,action: null == action ? _self.action : action // ignore: cast_nullable_to_non_nullable
as String,message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
