// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'mcp_call.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$McpCall {

 McpToolId get tool;/// When it was answered (UTC).
 DateTime get at;/// The project it named.
 String? get project;/// Why it was refused; null: it was answered.
 McpRefusal? get refusal;
/// Create a copy of McpCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$McpCallCopyWith<McpCall> get copyWith => _$McpCallCopyWithImpl<McpCall>(this as McpCall, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as McpCall;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is McpCall&&(identical(other.tool, _this.tool) || other.tool == _this.tool)&&(identical(other.at, _this.at) || other.at == _this.at)&&(identical(other.project, _this.project) || other.project == _this.project)&&(identical(other.refusal, _this.refusal) || other.refusal == _this.refusal));
}


@override
int get hashCode {
  final _this = this as McpCall;
  return Object.hash(runtimeType,_this.tool,_this.at,_this.project,_this.refusal);
}

@override
String toString() {
  final _this = this as McpCall;
  return 'McpCall(tool: ${_this.tool}, at: ${_this.at}, project: ${_this.project}, refusal: ${_this.refusal})';
}


}

/// @nodoc
abstract mixin class $McpCallCopyWith<$Res>  {
  factory $McpCallCopyWith(McpCall value, $Res Function(McpCall) _then) = _$McpCallCopyWithImpl;
@useResult
$Res call({
 McpToolId tool, DateTime at, String? project, McpRefusal? refusal
});




}
/// @nodoc
class _$McpCallCopyWithImpl<$Res>
    implements $McpCallCopyWith<$Res> {
  _$McpCallCopyWithImpl(this._self, this._then);

  final McpCall _self;
  final $Res Function(McpCall) _then;

/// Create a copy of McpCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? tool = null,Object? at = null,Object? project = freezed,Object? refusal = freezed,}) {
  return _then(McpCall(
tool: null == tool ? _self.tool : tool // ignore: cast_nullable_to_non_nullable
as McpToolId,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as DateTime,project: freezed == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String?,refusal: freezed == refusal ? _self.refusal : refusal // ignore: cast_nullable_to_non_nullable
as McpRefusal?,
  ));
}

}



/// @nodoc


class _McpCall implements McpCall {
  const _McpCall({required this.tool, required this.at, this.project, this.refusal});
  

@override final  McpToolId tool;
/// When it was answered (UTC).
@override final  DateTime at;
/// The project it named.
@override final  String? project;
/// Why it was refused; null: it was answered.
@override final  McpRefusal? refusal;

/// Create a copy of McpCall
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$McpCallCopyWith<_McpCall> get copyWith => __$McpCallCopyWithImpl<_McpCall>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _McpCall&&(identical(other.tool, tool) || other.tool == tool)&&(identical(other.at, at) || other.at == at)&&(identical(other.project, project) || other.project == project)&&(identical(other.refusal, refusal) || other.refusal == refusal));
}


@override
int get hashCode {
    return Object.hash(runtimeType,tool,at,project,refusal);
}

@override
String toString() {
    return 'McpCall(tool: $tool, at: $at, project: $project, refusal: $refusal)';
}


}

/// @nodoc
abstract mixin class _$McpCallCopyWith<$Res> implements $McpCallCopyWith<$Res> {
  factory _$McpCallCopyWith(_McpCall value, $Res Function(_McpCall) _then) = __$McpCallCopyWithImpl;
@override @useResult
$Res call({
 McpToolId tool, DateTime at, String? project, McpRefusal? refusal
});




}
/// @nodoc
class __$McpCallCopyWithImpl<$Res>
    implements _$McpCallCopyWith<$Res> {
  __$McpCallCopyWithImpl(this._self, this._then);

  final _McpCall _self;
  final $Res Function(_McpCall) _then;

/// Create a copy of McpCall
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? tool = null,Object? at = null,Object? project = freezed,Object? refusal = freezed,}) {
  return _then(_McpCall(
tool: null == tool ? _self.tool : tool // ignore: cast_nullable_to_non_nullable
as McpToolId,at: null == at ? _self.at : at // ignore: cast_nullable_to_non_nullable
as DateTime,project: freezed == project ? _self.project : project // ignore: cast_nullable_to_non_nullable
as String?,refusal: freezed == refusal ? _self.refusal : refusal // ignore: cast_nullable_to_non_nullable
as McpRefusal?,
  ));
}


}

// dart format on
