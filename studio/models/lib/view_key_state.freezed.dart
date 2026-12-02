// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'view_key_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ViewKeyState {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewKeyState);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'ViewKeyState()';
}


}

/// @nodoc
class $ViewKeyStateCopyWith<$Res>  {
$ViewKeyStateCopyWith(ViewKeyState _, $Res Function(ViewKeyState) __);
}



/// @nodoc


class ViewKeyStateOk implements ViewKeyState {
  const ViewKeyStateOk();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewKeyStateOk);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'ViewKeyState.ok()';
}


}




/// @nodoc


class ViewKeyStateRefused implements ViewKeyState {
  const ViewKeyStateRefused(this.status);
  

 final  StatusCode status;

/// Create a copy of ViewKeyState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ViewKeyStateRefusedCopyWith<ViewKeyStateRefused> get copyWith => _$ViewKeyStateRefusedCopyWithImpl<ViewKeyStateRefused>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewKeyStateRefused&&(identical(other.status, status) || other.status == status));
}


@override
int get hashCode {
    return Object.hash(runtimeType,status);
}

@override
String toString() {
    return 'ViewKeyState.refused(status: $status)';
}


}

/// @nodoc
abstract mixin class $ViewKeyStateRefusedCopyWith<$Res> implements $ViewKeyStateCopyWith<$Res> {
  factory $ViewKeyStateRefusedCopyWith(ViewKeyStateRefused value, $Res Function(ViewKeyStateRefused) _then) = _$ViewKeyStateRefusedCopyWithImpl;
@useResult
$Res call({
 StatusCode status
});




}
/// @nodoc
class _$ViewKeyStateRefusedCopyWithImpl<$Res>
    implements $ViewKeyStateRefusedCopyWith<$Res> {
  _$ViewKeyStateRefusedCopyWithImpl(this._self, this._then);

  final ViewKeyStateRefused _self;
  final $Res Function(ViewKeyStateRefused) _then;

/// Create a copy of ViewKeyState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? status = null,}) {
  return _then(ViewKeyStateRefused(
null == status ? _self.status : status // ignore: cast_nullable_to_non_nullable
as StatusCode,
  ));
}


}

/// @nodoc


class ViewKeyStateFailed implements ViewKeyState {
  const ViewKeyStateFailed();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ViewKeyStateFailed);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'ViewKeyState.failed()';
}


}




// dart format on
