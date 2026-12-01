// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'live_value.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$LiveValue {

 DateTime get time;/// The value, typed once where the sample enters (a wire value of
/// `subscribe`, a port's value of the flow engine).
 PlainValue get value; Quality get quality;
/// Create a copy of LiveValue
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$LiveValueCopyWith<LiveValue> get copyWith => _$LiveValueCopyWithImpl<LiveValue>(this as LiveValue, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as LiveValue;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is LiveValue&&(identical(other.time, _this.time) || other.time == _this.time)&&(identical(other.value, _this.value) || other.value == _this.value)&&(identical(other.quality, _this.quality) || other.quality == _this.quality));
}


@override
int get hashCode {
  final _this = this as LiveValue;
  return Object.hash(runtimeType,_this.time,_this.value,_this.quality);
}

@override
String toString() {
  final _this = this as LiveValue;
  return 'LiveValue(time: ${_this.time}, value: ${_this.value}, quality: ${_this.quality})';
}


}

/// @nodoc
abstract mixin class $LiveValueCopyWith<$Res>  {
  factory $LiveValueCopyWith(LiveValue value, $Res Function(LiveValue) _then) = _$LiveValueCopyWithImpl;
@useResult
$Res call({
 DateTime time, PlainValue value, Quality quality
});


$PlainValueCopyWith<$Res> get value;

}
/// @nodoc
class _$LiveValueCopyWithImpl<$Res>
    implements $LiveValueCopyWith<$Res> {
  _$LiveValueCopyWithImpl(this._self, this._then);

  final LiveValue _self;
  final $Res Function(LiveValue) _then;

/// Create a copy of LiveValue
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? time = null,Object? value = null,Object? quality = null,}) {
  return _then(LiveValue(
time: null == time ? _self.time : time // ignore: cast_nullable_to_non_nullable
as DateTime,value: null == value ? _self.value : value // ignore: cast_nullable_to_non_nullable
as PlainValue,quality: null == quality ? _self.quality : quality // ignore: cast_nullable_to_non_nullable
as Quality,
  ));
}
/// Create a copy of LiveValue
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PlainValueCopyWith<$Res> get value {
  
  return $PlainValueCopyWith<$Res>(_self.value, (value) {
    return _then(_self.copyWith(value: value));
  });
}
}



/// @nodoc


class _LiveValue implements LiveValue {
  const _LiveValue({required this.time, this.value = const PlainValue.nothing(), this.quality = Quality.good});
  

@override final  DateTime time;
/// The value, typed once where the sample enters (a wire value of
/// `subscribe`, a port's value of the flow engine).
@override@JsonKey() final  PlainValue value;
@override@JsonKey() final  Quality quality;

/// Create a copy of LiveValue
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$LiveValueCopyWith<_LiveValue> get copyWith => __$LiveValueCopyWithImpl<_LiveValue>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _LiveValue&&(identical(other.time, time) || other.time == time)&&(identical(other.value, value) || other.value == value)&&(identical(other.quality, quality) || other.quality == quality));
}


@override
int get hashCode {
    return Object.hash(runtimeType,time,value,quality);
}

@override
String toString() {
    return 'LiveValue(time: $time, value: $value, quality: $quality)';
}


}

/// @nodoc
abstract mixin class _$LiveValueCopyWith<$Res> implements $LiveValueCopyWith<$Res> {
  factory _$LiveValueCopyWith(_LiveValue value, $Res Function(_LiveValue) _then) = __$LiveValueCopyWithImpl;
@override @useResult
$Res call({
 DateTime time, PlainValue value, Quality quality
});


@override $PlainValueCopyWith<$Res> get value;

}
/// @nodoc
class __$LiveValueCopyWithImpl<$Res>
    implements _$LiveValueCopyWith<$Res> {
  __$LiveValueCopyWithImpl(this._self, this._then);

  final _LiveValue _self;
  final $Res Function(_LiveValue) _then;

/// Create a copy of LiveValue
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? time = null,Object? value = null,Object? quality = null,}) {
  return _then(_LiveValue(
time: null == time ? _self.time : time // ignore: cast_nullable_to_non_nullable
as DateTime,value: null == value ? _self.value : value // ignore: cast_nullable_to_non_nullable
as PlainValue,quality: null == quality ? _self.quality : quality // ignore: cast_nullable_to_non_nullable
as Quality,
  ));
}

/// Create a copy of LiveValue
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PlainValueCopyWith<$Res> get value {
  
  return $PlainValueCopyWith<$Res>(_self.value, (value) {
    return _then(_self.copyWith(value: value));
  });
}
}

// dart format on
