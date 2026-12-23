// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'mcp_client_info.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$McpClientInfo {

 String get id; String get name;/// When it was added (UTC).
 DateTime get added;/// When it last sent a request; null: never.
 DateTime? get lastUsed;/// It may take pictures of pages, which show live values.
 bool get maySee;
/// Create a copy of McpClientInfo
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$McpClientInfoCopyWith<McpClientInfo> get copyWith => _$McpClientInfoCopyWithImpl<McpClientInfo>(this as McpClientInfo, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as McpClientInfo;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is McpClientInfo&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.added, _this.added) || other.added == _this.added)&&(identical(other.lastUsed, _this.lastUsed) || other.lastUsed == _this.lastUsed)&&(identical(other.maySee, _this.maySee) || other.maySee == _this.maySee));
}


@override
int get hashCode {
  final _this = this as McpClientInfo;
  return Object.hash(runtimeType,_this.id,_this.name,_this.added,_this.lastUsed,_this.maySee);
}

@override
String toString() {
  final _this = this as McpClientInfo;
  return 'McpClientInfo(id: ${_this.id}, name: ${_this.name}, added: ${_this.added}, lastUsed: ${_this.lastUsed}, maySee: ${_this.maySee})';
}


}

/// @nodoc
abstract mixin class $McpClientInfoCopyWith<$Res>  {
  factory $McpClientInfoCopyWith(McpClientInfo value, $Res Function(McpClientInfo) _then) = _$McpClientInfoCopyWithImpl;
@useResult
$Res call({
 String id, String name, DateTime added, DateTime? lastUsed, bool maySee
});




}
/// @nodoc
class _$McpClientInfoCopyWithImpl<$Res>
    implements $McpClientInfoCopyWith<$Res> {
  _$McpClientInfoCopyWithImpl(this._self, this._then);

  final McpClientInfo _self;
  final $Res Function(McpClientInfo) _then;

/// Create a copy of McpClientInfo
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? name = null,Object? added = null,Object? lastUsed = freezed,Object? maySee = null,}) {
  return _then(McpClientInfo(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,added: null == added ? _self.added : added // ignore: cast_nullable_to_non_nullable
as DateTime,lastUsed: freezed == lastUsed ? _self.lastUsed : lastUsed // ignore: cast_nullable_to_non_nullable
as DateTime?,maySee: null == maySee ? _self.maySee : maySee // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}



/// @nodoc


class _McpClientInfo implements McpClientInfo {
  const _McpClientInfo({required this.id, required this.name, required this.added, this.lastUsed, this.maySee = false});
  

@override final  String id;
@override final  String name;
/// When it was added (UTC).
@override final  DateTime added;
/// When it last sent a request; null: never.
@override final  DateTime? lastUsed;
/// It may take pictures of pages, which show live values.
@override@JsonKey() final  bool maySee;

/// Create a copy of McpClientInfo
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$McpClientInfoCopyWith<_McpClientInfo> get copyWith => __$McpClientInfoCopyWithImpl<_McpClientInfo>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _McpClientInfo&&(identical(other.id, id) || other.id == id)&&(identical(other.name, name) || other.name == name)&&(identical(other.added, added) || other.added == added)&&(identical(other.lastUsed, lastUsed) || other.lastUsed == lastUsed)&&(identical(other.maySee, maySee) || other.maySee == maySee));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,name,added,lastUsed,maySee);
}

@override
String toString() {
    return 'McpClientInfo(id: $id, name: $name, added: $added, lastUsed: $lastUsed, maySee: $maySee)';
}


}

/// @nodoc
abstract mixin class _$McpClientInfoCopyWith<$Res> implements $McpClientInfoCopyWith<$Res> {
  factory _$McpClientInfoCopyWith(_McpClientInfo value, $Res Function(_McpClientInfo) _then) = __$McpClientInfoCopyWithImpl;
@override @useResult
$Res call({
 String id, String name, DateTime added, DateTime? lastUsed, bool maySee
});




}
/// @nodoc
class __$McpClientInfoCopyWithImpl<$Res>
    implements _$McpClientInfoCopyWith<$Res> {
  __$McpClientInfoCopyWithImpl(this._self, this._then);

  final _McpClientInfo _self;
  final $Res Function(_McpClientInfo) _then;

/// Create a copy of McpClientInfo
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? name = null,Object? added = null,Object? lastUsed = freezed,Object? maySee = null,}) {
  return _then(_McpClientInfo(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,added: null == added ? _self.added : added // ignore: cast_nullable_to_non_nullable
as DateTime,lastUsed: freezed == lastUsed ? _self.lastUsed : lastUsed // ignore: cast_nullable_to_non_nullable
as DateTime?,maySee: null == maySee ? _self.maySee : maySee // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
