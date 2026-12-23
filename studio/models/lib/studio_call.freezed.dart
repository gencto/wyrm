// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'studio_call.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$StudioCall {

 int get id;/// The tool's input; empty for a draft, whose text is asked for.
 JsonMap get args;/// Null: this Studio has no such call.
 StudioCallOp? get op;/// How long the text of a draft is.
 int get bytes;/// It has its answer, or its time is over.
 bool get done;
/// Create a copy of StudioCall
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$StudioCallCopyWith<StudioCall> get copyWith => _$StudioCallCopyWithImpl<StudioCall>(this as StudioCall, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as StudioCall;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is StudioCall&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.args, _this.args) || other.args == _this.args)&&(identical(other.op, _this.op) || other.op == _this.op)&&(identical(other.bytes, _this.bytes) || other.bytes == _this.bytes)&&(identical(other.done, _this.done) || other.done == _this.done));
}


@override
int get hashCode {
  final _this = this as StudioCall;
  return Object.hash(runtimeType,_this.id,_this.args,_this.op,_this.bytes,_this.done);
}

@override
String toString() {
  final _this = this as StudioCall;
  return 'StudioCall(id: ${_this.id}, args: ${_this.args}, op: ${_this.op}, bytes: ${_this.bytes}, done: ${_this.done})';
}


}

/// @nodoc
abstract mixin class $StudioCallCopyWith<$Res>  {
  factory $StudioCallCopyWith(StudioCall value, $Res Function(StudioCall) _then) = _$StudioCallCopyWithImpl;
@useResult
$Res call({
 int id, JsonMap args, StudioCallOp? op, int bytes, bool done
});




}
/// @nodoc
class _$StudioCallCopyWithImpl<$Res>
    implements $StudioCallCopyWith<$Res> {
  _$StudioCallCopyWithImpl(this._self, this._then);

  final StudioCall _self;
  final $Res Function(StudioCall) _then;

/// Create a copy of StudioCall
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? args = null,Object? op = freezed,Object? bytes = null,Object? done = null,}) {
  return _then(StudioCall(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as int,args: null == args ? _self.args : args // ignore: cast_nullable_to_non_nullable
as JsonMap,op: freezed == op ? _self.op : op // ignore: cast_nullable_to_non_nullable
as StudioCallOp?,bytes: null == bytes ? _self.bytes : bytes // ignore: cast_nullable_to_non_nullable
as int,done: null == done ? _self.done : done // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}

}



/// @nodoc


class _StudioCall implements StudioCall {
  const _StudioCall({required this.id, required this.args, this.op, this.bytes = 0, this.done = false});
  

@override final  int id;
/// The tool's input; empty for a draft, whose text is asked for.
@override final  JsonMap args;
/// Null: this Studio has no such call.
@override final  StudioCallOp? op;
/// How long the text of a draft is.
@override@JsonKey() final  int bytes;
/// It has its answer, or its time is over.
@override@JsonKey() final  bool done;

/// Create a copy of StudioCall
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$StudioCallCopyWith<_StudioCall> get copyWith => __$StudioCallCopyWithImpl<_StudioCall>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _StudioCall&&(identical(other.id, id) || other.id == id)&&(identical(other.args, args) || other.args == args)&&(identical(other.op, op) || other.op == op)&&(identical(other.bytes, bytes) || other.bytes == bytes)&&(identical(other.done, done) || other.done == done));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,args,op,bytes,done);
}

@override
String toString() {
    return 'StudioCall(id: $id, args: $args, op: $op, bytes: $bytes, done: $done)';
}


}

/// @nodoc
abstract mixin class _$StudioCallCopyWith<$Res> implements $StudioCallCopyWith<$Res> {
  factory _$StudioCallCopyWith(_StudioCall value, $Res Function(_StudioCall) _then) = __$StudioCallCopyWithImpl;
@override @useResult
$Res call({
 int id, JsonMap args, StudioCallOp? op, int bytes, bool done
});




}
/// @nodoc
class __$StudioCallCopyWithImpl<$Res>
    implements _$StudioCallCopyWith<$Res> {
  __$StudioCallCopyWithImpl(this._self, this._then);

  final _StudioCall _self;
  final $Res Function(_StudioCall) _then;

/// Create a copy of StudioCall
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? args = null,Object? op = freezed,Object? bytes = null,Object? done = null,}) {
  return _then(_StudioCall(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as int,args: null == args ? _self.args : args // ignore: cast_nullable_to_non_nullable
as JsonMap,op: freezed == op ? _self.op : op // ignore: cast_nullable_to_non_nullable
as StudioCallOp?,bytes: null == bytes ? _self.bytes : bytes // ignore: cast_nullable_to_non_nullable
as int,done: null == done ? _self.done : done // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

// dart format on
