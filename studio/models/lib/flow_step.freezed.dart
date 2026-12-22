// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'flow_step.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$FlowStep {

/// Its full name, as the progress map keys it: the `id` param behind
/// the instances of custom blocks it lives in (`j1/copy`); for a
/// repeated step, the repeat's node and the `id` (`brokers/configure`),
/// the key of the map's `repeated`.
 String get name;/// Its `title` param; its `id` when it has none.
 String get title;/// The node of the flow's own level that holds it: the `step` block,
/// or the instance of the custom block (or the `repeat`) it is inside
/// of. A pick of the step selects it on the canvas.
 String get block;/// The pipeline it reports into (`main` when the block names none).
 String get pipeline;/// Its `stage` param: steps with one stage name share a column, titled
/// with it; null: its column comes from the graph.
 String? get stage;/// Its `total` param: it counts `done` events up to it.
 int? get total;/// Its column in the pipeline (0 first) and its lane in that column.
 int get column; int get lane;/// The step of a repeated block: one instance per row of the repeat.
 bool get repeated;/// For a repeated step, the `repeat` that runs it, node by node from
/// the flow's own level (`[brokers]`; `[m1, brokers]` inside the
/// instance `m1` of a custom block): where a row of it opens. Empty
/// for any other step.
 IList<String> get repeat;/// The step of an instance made once per item (`each`, spec 06
/// 0.2.47): one row of the pipeline for all its copies. Each copy's
/// own step (`<instance>/<n>/<id>`, in the progress map's `steps`),
/// its number and its item as the label, in the order of the list.
/// Empty for any other step.
 IList<RepeatRow> get copies;/// For a step of copies, the instance with `each`, node by node from
/// the flow's own level: where a copy of it opens. Empty for any
/// other step.
 IList<String> get each;
/// Create a copy of FlowStep
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FlowStepCopyWith<FlowStep> get copyWith => _$FlowStepCopyWithImpl<FlowStep>(this as FlowStep, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as FlowStep;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is FlowStep&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.title, _this.title) || other.title == _this.title)&&(identical(other.block, _this.block) || other.block == _this.block)&&(identical(other.pipeline, _this.pipeline) || other.pipeline == _this.pipeline)&&(identical(other.stage, _this.stage) || other.stage == _this.stage)&&(identical(other.total, _this.total) || other.total == _this.total)&&(identical(other.column, _this.column) || other.column == _this.column)&&(identical(other.lane, _this.lane) || other.lane == _this.lane)&&(identical(other.repeated, _this.repeated) || other.repeated == _this.repeated)&&const DeepCollectionEquality().equals(other.repeat, _this.repeat)&&const DeepCollectionEquality().equals(other.copies, _this.copies)&&const DeepCollectionEquality().equals(other.each, _this.each));
}


@override
int get hashCode {
  final _this = this as FlowStep;
  return Object.hash(runtimeType,_this.name,_this.title,_this.block,_this.pipeline,_this.stage,_this.total,_this.column,_this.lane,_this.repeated,const DeepCollectionEquality().hash(_this.repeat),const DeepCollectionEquality().hash(_this.copies),const DeepCollectionEquality().hash(_this.each));
}

@override
String toString() {
  final _this = this as FlowStep;
  return 'FlowStep(name: ${_this.name}, title: ${_this.title}, block: ${_this.block}, pipeline: ${_this.pipeline}, stage: ${_this.stage}, total: ${_this.total}, column: ${_this.column}, lane: ${_this.lane}, repeated: ${_this.repeated}, repeat: ${_this.repeat}, copies: ${_this.copies}, each: ${_this.each})';
}


}

/// @nodoc
abstract mixin class $FlowStepCopyWith<$Res>  {
  factory $FlowStepCopyWith(FlowStep value, $Res Function(FlowStep) _then) = _$FlowStepCopyWithImpl;
@useResult
$Res call({
 String name, String title, String block, String pipeline, String? stage, int? total, int column, int lane, bool repeated, IList<String> repeat, IList<RepeatRow> copies, IList<String> each
});




}
/// @nodoc
class _$FlowStepCopyWithImpl<$Res>
    implements $FlowStepCopyWith<$Res> {
  _$FlowStepCopyWithImpl(this._self, this._then);

  final FlowStep _self;
  final $Res Function(FlowStep) _then;

/// Create a copy of FlowStep
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? title = null,Object? block = null,Object? pipeline = null,Object? stage = freezed,Object? total = freezed,Object? column = null,Object? lane = null,Object? repeated = null,Object? repeat = null,Object? copies = null,Object? each = null,}) {
  return _then(FlowStep(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,block: null == block ? _self.block : block // ignore: cast_nullable_to_non_nullable
as String,pipeline: null == pipeline ? _self.pipeline : pipeline // ignore: cast_nullable_to_non_nullable
as String,stage: freezed == stage ? _self.stage : stage // ignore: cast_nullable_to_non_nullable
as String?,total: freezed == total ? _self.total : total // ignore: cast_nullable_to_non_nullable
as int?,column: null == column ? _self.column : column // ignore: cast_nullable_to_non_nullable
as int,lane: null == lane ? _self.lane : lane // ignore: cast_nullable_to_non_nullable
as int,repeated: null == repeated ? _self.repeated : repeated // ignore: cast_nullable_to_non_nullable
as bool,repeat: null == repeat ? _self.repeat : repeat // ignore: cast_nullable_to_non_nullable
as IList<String>,copies: null == copies ? _self.copies : copies // ignore: cast_nullable_to_non_nullable
as IList<RepeatRow>,each: null == each ? _self.each : each // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}

}



/// @nodoc


class _FlowStep implements FlowStep {
  const _FlowStep({required this.name, required this.title, required this.block, this.pipeline = 'main', this.stage, this.total, this.column = 0, this.lane = 0, this.repeated = false, this.repeat = const IListConst([]), this.copies = const IListConst([]), this.each = const IListConst([])});
  

/// Its full name, as the progress map keys it: the `id` param behind
/// the instances of custom blocks it lives in (`j1/copy`); for a
/// repeated step, the repeat's node and the `id` (`brokers/configure`),
/// the key of the map's `repeated`.
@override final  String name;
/// Its `title` param; its `id` when it has none.
@override final  String title;
/// The node of the flow's own level that holds it: the `step` block,
/// or the instance of the custom block (or the `repeat`) it is inside
/// of. A pick of the step selects it on the canvas.
@override final  String block;
/// The pipeline it reports into (`main` when the block names none).
@override@JsonKey() final  String pipeline;
/// Its `stage` param: steps with one stage name share a column, titled
/// with it; null: its column comes from the graph.
@override final  String? stage;
/// Its `total` param: it counts `done` events up to it.
@override final  int? total;
/// Its column in the pipeline (0 first) and its lane in that column.
@override@JsonKey() final  int column;
@override@JsonKey() final  int lane;
/// The step of a repeated block: one instance per row of the repeat.
@override@JsonKey() final  bool repeated;
/// For a repeated step, the `repeat` that runs it, node by node from
/// the flow's own level (`[brokers]`; `[m1, brokers]` inside the
/// instance `m1` of a custom block): where a row of it opens. Empty
/// for any other step.
@override@JsonKey() final  IList<String> repeat;
/// The step of an instance made once per item (`each`, spec 06
/// 0.2.47): one row of the pipeline for all its copies. Each copy's
/// own step (`<instance>/<n>/<id>`, in the progress map's `steps`),
/// its number and its item as the label, in the order of the list.
/// Empty for any other step.
@override@JsonKey() final  IList<RepeatRow> copies;
/// For a step of copies, the instance with `each`, node by node from
/// the flow's own level: where a copy of it opens. Empty for any
/// other step.
@override@JsonKey() final  IList<String> each;

/// Create a copy of FlowStep
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$FlowStepCopyWith<_FlowStep> get copyWith => __$FlowStepCopyWithImpl<_FlowStep>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _FlowStep&&(identical(other.name, name) || other.name == name)&&(identical(other.title, title) || other.title == title)&&(identical(other.block, block) || other.block == block)&&(identical(other.pipeline, pipeline) || other.pipeline == pipeline)&&(identical(other.stage, stage) || other.stage == stage)&&(identical(other.total, total) || other.total == total)&&(identical(other.column, column) || other.column == column)&&(identical(other.lane, lane) || other.lane == lane)&&(identical(other.repeated, repeated) || other.repeated == repeated)&&const DeepCollectionEquality().equals(other.repeat, repeat)&&const DeepCollectionEquality().equals(other.copies, copies)&&const DeepCollectionEquality().equals(other.each, each));
}


@override
int get hashCode {
    return Object.hash(runtimeType,name,title,block,pipeline,stage,total,column,lane,repeated,const DeepCollectionEquality().hash(repeat),const DeepCollectionEquality().hash(copies),const DeepCollectionEquality().hash(each));
}

@override
String toString() {
    return 'FlowStep(name: $name, title: $title, block: $block, pipeline: $pipeline, stage: $stage, total: $total, column: $column, lane: $lane, repeated: $repeated, repeat: $repeat, copies: $copies, each: $each)';
}


}

/// @nodoc
abstract mixin class _$FlowStepCopyWith<$Res> implements $FlowStepCopyWith<$Res> {
  factory _$FlowStepCopyWith(_FlowStep value, $Res Function(_FlowStep) _then) = __$FlowStepCopyWithImpl;
@override @useResult
$Res call({
 String name, String title, String block, String pipeline, String? stage, int? total, int column, int lane, bool repeated, IList<String> repeat, IList<RepeatRow> copies, IList<String> each
});




}
/// @nodoc
class __$FlowStepCopyWithImpl<$Res>
    implements _$FlowStepCopyWith<$Res> {
  __$FlowStepCopyWithImpl(this._self, this._then);

  final _FlowStep _self;
  final $Res Function(_FlowStep) _then;

/// Create a copy of FlowStep
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? title = null,Object? block = null,Object? pipeline = null,Object? stage = freezed,Object? total = freezed,Object? column = null,Object? lane = null,Object? repeated = null,Object? repeat = null,Object? copies = null,Object? each = null,}) {
  return _then(_FlowStep(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,title: null == title ? _self.title : title // ignore: cast_nullable_to_non_nullable
as String,block: null == block ? _self.block : block // ignore: cast_nullable_to_non_nullable
as String,pipeline: null == pipeline ? _self.pipeline : pipeline // ignore: cast_nullable_to_non_nullable
as String,stage: freezed == stage ? _self.stage : stage // ignore: cast_nullable_to_non_nullable
as String?,total: freezed == total ? _self.total : total // ignore: cast_nullable_to_non_nullable
as int?,column: null == column ? _self.column : column // ignore: cast_nullable_to_non_nullable
as int,lane: null == lane ? _self.lane : lane // ignore: cast_nullable_to_non_nullable
as int,repeated: null == repeated ? _self.repeated : repeated // ignore: cast_nullable_to_non_nullable
as bool,repeat: null == repeat ? _self.repeat : repeat // ignore: cast_nullable_to_non_nullable
as IList<String>,copies: null == copies ? _self.copies : copies // ignore: cast_nullable_to_non_nullable
as IList<RepeatRow>,each: null == each ? _self.each : each // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}


}

// dart format on
