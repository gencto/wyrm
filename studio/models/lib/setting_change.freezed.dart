// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'setting_change.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SettingChange {

/// The client's name.
 String get client; StudioSetting get setting;/// The value before, as the setting is written.
 JsonValue get before;/// The panel or the project, for a setting of one.
 String? get of;
/// Create a copy of SettingChange
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SettingChangeCopyWith<SettingChange> get copyWith => _$SettingChangeCopyWithImpl<SettingChange>(this as SettingChange, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as SettingChange;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is SettingChange&&(identical(other.client, _this.client) || other.client == _this.client)&&(identical(other.setting, _this.setting) || other.setting == _this.setting)&&(identical(other.before, _this.before) || other.before == _this.before)&&(identical(other.of, _this.of) || other.of == _this.of));
}


@override
int get hashCode {
  final _this = this as SettingChange;
  return Object.hash(runtimeType,_this.client,_this.setting,_this.before,_this.of);
}

@override
String toString() {
  final _this = this as SettingChange;
  return 'SettingChange(client: ${_this.client}, setting: ${_this.setting}, before: ${_this.before}, of: ${_this.of})';
}


}

/// @nodoc
abstract mixin class $SettingChangeCopyWith<$Res>  {
  factory $SettingChangeCopyWith(SettingChange value, $Res Function(SettingChange) _then) = _$SettingChangeCopyWithImpl;
@useResult
$Res call({
 String client, StudioSetting setting, JsonValue before, String? of
});




}
/// @nodoc
class _$SettingChangeCopyWithImpl<$Res>
    implements $SettingChangeCopyWith<$Res> {
  _$SettingChangeCopyWithImpl(this._self, this._then);

  final SettingChange _self;
  final $Res Function(SettingChange) _then;

/// Create a copy of SettingChange
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? client = null,Object? setting = null,Object? before = null,Object? of = freezed,}) {
  return _then(SettingChange(
client: null == client ? _self.client : client // ignore: cast_nullable_to_non_nullable
as String,setting: null == setting ? _self.setting : setting // ignore: cast_nullable_to_non_nullable
as StudioSetting,before: null == before ? _self.before : before // ignore: cast_nullable_to_non_nullable
as JsonValue,of: freezed == of ? _self.of : of // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

}



/// @nodoc


class _SettingChange implements SettingChange {
  const _SettingChange({required this.client, required this.setting, required this.before, this.of});
  

/// The client's name.
@override final  String client;
@override final  StudioSetting setting;
/// The value before, as the setting is written.
@override final  JsonValue before;
/// The panel or the project, for a setting of one.
@override final  String? of;

/// Create a copy of SettingChange
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$SettingChangeCopyWith<_SettingChange> get copyWith => __$SettingChangeCopyWithImpl<_SettingChange>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _SettingChange&&(identical(other.client, client) || other.client == client)&&(identical(other.setting, setting) || other.setting == setting)&&(identical(other.before, before) || other.before == before)&&(identical(other.of, of) || other.of == of));
}


@override
int get hashCode {
    return Object.hash(runtimeType,client,setting,before,of);
}

@override
String toString() {
    return 'SettingChange(client: $client, setting: $setting, before: $before, of: $of)';
}


}

/// @nodoc
abstract mixin class _$SettingChangeCopyWith<$Res> implements $SettingChangeCopyWith<$Res> {
  factory _$SettingChangeCopyWith(_SettingChange value, $Res Function(_SettingChange) _then) = __$SettingChangeCopyWithImpl;
@override @useResult
$Res call({
 String client, StudioSetting setting, JsonValue before, String? of
});




}
/// @nodoc
class __$SettingChangeCopyWithImpl<$Res>
    implements _$SettingChangeCopyWith<$Res> {
  __$SettingChangeCopyWithImpl(this._self, this._then);

  final _SettingChange _self;
  final $Res Function(_SettingChange) _then;

/// Create a copy of SettingChange
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? client = null,Object? setting = null,Object? before = null,Object? of = freezed,}) {
  return _then(_SettingChange(
client: null == client ? _self.client : client // ignore: cast_nullable_to_non_nullable
as String,setting: null == setting ? _self.setting : setting // ignore: cast_nullable_to_non_nullable
as StudioSetting,before: null == before ? _self.before : before // ignore: cast_nullable_to_non_nullable
as JsonValue,of: freezed == of ? _self.of : of // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}


}

// dart format on
