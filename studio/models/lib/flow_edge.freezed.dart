// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'flow_edge.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$FlowEdge {

 String get from; String get fromPort; String get to; String get toPort;/// The copy of [from] whose output it reads, when [from] is an
/// instance made once per item (`each`, spec 06 0.2.47): the edge is
/// written `<from>/<fromCopy>.<fromPort>`. Null for any other source.
 int? get fromCopy;/// The copy of [to] whose input alone it feeds (`<to>/<toCopy>.<port>`);
/// null: the input of the node, or of every copy.
 int? get toCopy;
/// Create a copy of FlowEdge
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FlowEdgeCopyWith<FlowEdge> get copyWith => _$FlowEdgeCopyWithImpl<FlowEdge>(this as FlowEdge, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as FlowEdge;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is FlowEdge&&(identical(other.from, _this.from) || other.from == _this.from)&&(identical(other.fromPort, _this.fromPort) || other.fromPort == _this.fromPort)&&(identical(other.to, _this.to) || other.to == _this.to)&&(identical(other.toPort, _this.toPort) || other.toPort == _this.toPort)&&(identical(other.fromCopy, _this.fromCopy) || other.fromCopy == _this.fromCopy)&&(identical(other.toCopy, _this.toCopy) || other.toCopy == _this.toCopy));
}


@override
int get hashCode {
  final _this = this as FlowEdge;
  return Object.hash(runtimeType,_this.from,_this.fromPort,_this.to,_this.toPort,_this.fromCopy,_this.toCopy);
}

@override
String toString() {
  final _this = this as FlowEdge;
  return 'FlowEdge(from: ${_this.from}, fromPort: ${_this.fromPort}, to: ${_this.to}, toPort: ${_this.toPort}, fromCopy: ${_this.fromCopy}, toCopy: ${_this.toCopy})';
}


}

/// @nodoc
abstract mixin class $FlowEdgeCopyWith<$Res>  {
  factory $FlowEdgeCopyWith(FlowEdge value, $Res Function(FlowEdge) _then) = _$FlowEdgeCopyWithImpl;
@useResult
$Res call({
 String from, String fromPort, String to, String toPort, int? fromCopy, int? toCopy
});




}
/// @nodoc
class _$FlowEdgeCopyWithImpl<$Res>
    implements $FlowEdgeCopyWith<$Res> {
  _$FlowEdgeCopyWithImpl(this._self, this._then);

  final FlowEdge _self;
  final $Res Function(FlowEdge) _then;

/// Create a copy of FlowEdge
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? from = null,Object? fromPort = null,Object? to = null,Object? toPort = null,Object? fromCopy = freezed,Object? toCopy = freezed,}) {
  return _then(FlowEdge(
from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as String,fromPort: null == fromPort ? _self.fromPort : fromPort // ignore: cast_nullable_to_non_nullable
as String,to: null == to ? _self.to : to // ignore: cast_nullable_to_non_nullable
as String,toPort: null == toPort ? _self.toPort : toPort // ignore: cast_nullable_to_non_nullable
as String,fromCopy: freezed == fromCopy ? _self.fromCopy : fromCopy // ignore: cast_nullable_to_non_nullable
as int?,toCopy: freezed == toCopy ? _self.toCopy : toCopy // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}

}



/// @nodoc


class _FlowEdge extends FlowEdge {
  const _FlowEdge({required this.from, required this.fromPort, required this.to, required this.toPort, this.fromCopy, this.toCopy}): super._();
  

@override final  String from;
@override final  String fromPort;
@override final  String to;
@override final  String toPort;
/// The copy of [from] whose output it reads, when [from] is an
/// instance made once per item (`each`, spec 06 0.2.47): the edge is
/// written `<from>/<fromCopy>.<fromPort>`. Null for any other source.
@override final  int? fromCopy;
/// The copy of [to] whose input alone it feeds (`<to>/<toCopy>.<port>`);
/// null: the input of the node, or of every copy.
@override final  int? toCopy;

/// Create a copy of FlowEdge
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$FlowEdgeCopyWith<_FlowEdge> get copyWith => __$FlowEdgeCopyWithImpl<_FlowEdge>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _FlowEdge&&(identical(other.from, from) || other.from == from)&&(identical(other.fromPort, fromPort) || other.fromPort == fromPort)&&(identical(other.to, to) || other.to == to)&&(identical(other.toPort, toPort) || other.toPort == toPort)&&(identical(other.fromCopy, fromCopy) || other.fromCopy == fromCopy)&&(identical(other.toCopy, toCopy) || other.toCopy == toCopy));
}


@override
int get hashCode {
    return Object.hash(runtimeType,from,fromPort,to,toPort,fromCopy,toCopy);
}

@override
String toString() {
    return 'FlowEdge(from: $from, fromPort: $fromPort, to: $to, toPort: $toPort, fromCopy: $fromCopy, toCopy: $toCopy)';
}


}

/// @nodoc
abstract mixin class _$FlowEdgeCopyWith<$Res> implements $FlowEdgeCopyWith<$Res> {
  factory _$FlowEdgeCopyWith(_FlowEdge value, $Res Function(_FlowEdge) _then) = __$FlowEdgeCopyWithImpl;
@override @useResult
$Res call({
 String from, String fromPort, String to, String toPort, int? fromCopy, int? toCopy
});




}
/// @nodoc
class __$FlowEdgeCopyWithImpl<$Res>
    implements _$FlowEdgeCopyWith<$Res> {
  __$FlowEdgeCopyWithImpl(this._self, this._then);

  final _FlowEdge _self;
  final $Res Function(_FlowEdge) _then;

/// Create a copy of FlowEdge
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? from = null,Object? fromPort = null,Object? to = null,Object? toPort = null,Object? fromCopy = freezed,Object? toCopy = freezed,}) {
  return _then(_FlowEdge(
from: null == from ? _self.from : from // ignore: cast_nullable_to_non_nullable
as String,fromPort: null == fromPort ? _self.fromPort : fromPort // ignore: cast_nullable_to_non_nullable
as String,to: null == to ? _self.to : to // ignore: cast_nullable_to_non_nullable
as String,toPort: null == toPort ? _self.toPort : toPort // ignore: cast_nullable_to_non_nullable
as String,fromCopy: freezed == fromCopy ? _self.fromCopy : fromCopy // ignore: cast_nullable_to_non_nullable
as int?,toCopy: freezed == toCopy ? _self.toCopy : toCopy // ignore: cast_nullable_to_non_nullable
as int?,
  ));
}


}

// dart format on
