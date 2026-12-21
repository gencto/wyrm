// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'node_type.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$NodeType {

 BlockType get type; String get category;/// [category] as a palette section the editor knows, decoded with the
/// catalog; null for a category the engine adds later (it is drawn by
/// its text, after the known ones).
 BlockCategory? get knownCategory; String get description; IList<String> get inputs; IList<String> get outputs;/// The ports of [inputs] the editor treats in its own way
/// ([EnginePort]), by name, decoded with the catalog. A port with
/// another name is not here; nor are a custom block's ports, which are
/// its author's names.
 IMap<String, EnginePort> get knownInputs;/// The ports of [outputs] the editor treats in its own way, as
/// [knownInputs].
 IMap<String, EnginePort> get knownOutputs;/// Ports a parameter adds: `(param, prefix, defaults)`.
 String? get dynInParam; String get dynInPrefix; IList<String> get dynInDefaults; String? get dynOutParam; String get dynOutPrefix; IList<String> get dynOutDefaults; IList<ParamSpec> get params;/// The type of each port (ADR 0038 §2), by port name.
 IMap<String, PortType> get portTypes;/// Whether inputs repeat as outputs named like them (ADR 0038 §1); null
/// when the catalog does not say.
 bool? get echoInputs;/// Whether its operand inputs (`in`, the variable inputs) take a typed
/// constant in the node's config `values` (catalog `values: true`, ADR
/// 0038 §7).
 bool get takesValues;/// The parameter behind the variable inputs is a map and its keys name
/// the ports (catalog `dyn_inputs.keys`, ADR 0040 §2: `invoke.args` →
/// `arg.<name>`).
 bool get dynInKeys;/// `dataflows/<id>` ▸ `trigger {node}` runs a node of this type once
/// (catalog `trigger: true`, ADR 0040 §2).
 bool get trigger;/// A custom block's inputs that only the block itself feeds (spec 06
/// 0.2.44, `read_only`): an instance takes no wire and no constant
/// into them; their echo may still be read.
 ISet<String> get readOnlyInputs;/// A trigger block, a binding block or both (catalog `kind`, spec 06
/// 0.2.46); null when the catalog does not say (an older engine).
 BlockNature? get nature;/// The ports that fire and the outputs that send events, by port
/// name (catalog `roles`, ADR 0077 §2). Empty on an older engine.
 IMap<String, PortRole> get roles;/// The entries' numbers name the variable inputs
/// (`dyn_inputs.index`: `conditions` → `value.<n>`).
 bool get dynInIndex;/// More families of input ports (`dyn_inputs_more`).
 IList<DynInputs> get dynInMore;
/// Create a copy of NodeType
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NodeTypeCopyWith<NodeType> get copyWith => _$NodeTypeCopyWithImpl<NodeType>(this as NodeType, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as NodeType;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NodeType&&(identical(other.type, _this.type) || other.type == _this.type)&&(identical(other.category, _this.category) || other.category == _this.category)&&(identical(other.knownCategory, _this.knownCategory) || other.knownCategory == _this.knownCategory)&&(identical(other.description, _this.description) || other.description == _this.description)&&const DeepCollectionEquality().equals(other.inputs, _this.inputs)&&const DeepCollectionEquality().equals(other.outputs, _this.outputs)&&(identical(other.knownInputs, _this.knownInputs) || other.knownInputs == _this.knownInputs)&&(identical(other.knownOutputs, _this.knownOutputs) || other.knownOutputs == _this.knownOutputs)&&(identical(other.dynInParam, _this.dynInParam) || other.dynInParam == _this.dynInParam)&&(identical(other.dynInPrefix, _this.dynInPrefix) || other.dynInPrefix == _this.dynInPrefix)&&const DeepCollectionEquality().equals(other.dynInDefaults, _this.dynInDefaults)&&(identical(other.dynOutParam, _this.dynOutParam) || other.dynOutParam == _this.dynOutParam)&&(identical(other.dynOutPrefix, _this.dynOutPrefix) || other.dynOutPrefix == _this.dynOutPrefix)&&const DeepCollectionEquality().equals(other.dynOutDefaults, _this.dynOutDefaults)&&const DeepCollectionEquality().equals(other.params, _this.params)&&(identical(other.portTypes, _this.portTypes) || other.portTypes == _this.portTypes)&&(identical(other.echoInputs, _this.echoInputs) || other.echoInputs == _this.echoInputs)&&(identical(other.takesValues, _this.takesValues) || other.takesValues == _this.takesValues)&&(identical(other.dynInKeys, _this.dynInKeys) || other.dynInKeys == _this.dynInKeys)&&(identical(other.trigger, _this.trigger) || other.trigger == _this.trigger)&&const DeepCollectionEquality().equals(other.readOnlyInputs, _this.readOnlyInputs)&&(identical(other.nature, _this.nature) || other.nature == _this.nature)&&(identical(other.roles, _this.roles) || other.roles == _this.roles)&&(identical(other.dynInIndex, _this.dynInIndex) || other.dynInIndex == _this.dynInIndex)&&const DeepCollectionEquality().equals(other.dynInMore, _this.dynInMore));
}


@override
int get hashCode {
  final _this = this as NodeType;
  return Object.hashAll([runtimeType,_this.type,_this.category,_this.knownCategory,_this.description,const DeepCollectionEquality().hash(_this.inputs),const DeepCollectionEquality().hash(_this.outputs),_this.knownInputs,_this.knownOutputs,_this.dynInParam,_this.dynInPrefix,const DeepCollectionEquality().hash(_this.dynInDefaults),_this.dynOutParam,_this.dynOutPrefix,const DeepCollectionEquality().hash(_this.dynOutDefaults),const DeepCollectionEquality().hash(_this.params),_this.portTypes,_this.echoInputs,_this.takesValues,_this.dynInKeys,_this.trigger,const DeepCollectionEquality().hash(_this.readOnlyInputs),_this.nature,_this.roles,_this.dynInIndex,const DeepCollectionEquality().hash(_this.dynInMore)]);
}

@override
String toString() {
  final _this = this as NodeType;
  return 'NodeType(type: ${_this.type}, category: ${_this.category}, knownCategory: ${_this.knownCategory}, description: ${_this.description}, inputs: ${_this.inputs}, outputs: ${_this.outputs}, knownInputs: ${_this.knownInputs}, knownOutputs: ${_this.knownOutputs}, dynInParam: ${_this.dynInParam}, dynInPrefix: ${_this.dynInPrefix}, dynInDefaults: ${_this.dynInDefaults}, dynOutParam: ${_this.dynOutParam}, dynOutPrefix: ${_this.dynOutPrefix}, dynOutDefaults: ${_this.dynOutDefaults}, params: ${_this.params}, portTypes: ${_this.portTypes}, echoInputs: ${_this.echoInputs}, takesValues: ${_this.takesValues}, dynInKeys: ${_this.dynInKeys}, trigger: ${_this.trigger}, readOnlyInputs: ${_this.readOnlyInputs}, nature: ${_this.nature}, roles: ${_this.roles}, dynInIndex: ${_this.dynInIndex}, dynInMore: ${_this.dynInMore})';
}


}

/// @nodoc
abstract mixin class $NodeTypeCopyWith<$Res>  {
  factory $NodeTypeCopyWith(NodeType value, $Res Function(NodeType) _then) = _$NodeTypeCopyWithImpl;
@useResult
$Res call({
 BlockType type, String category, BlockCategory? knownCategory, String description, IList<String> inputs, IList<String> outputs, IMap<String, EnginePort> knownInputs, IMap<String, EnginePort> knownOutputs, String? dynInParam, String dynInPrefix, IList<String> dynInDefaults, String? dynOutParam, String dynOutPrefix, IList<String> dynOutDefaults, IList<ParamSpec> params, IMap<String, PortType> portTypes, bool? echoInputs, bool takesValues, bool dynInKeys, bool trigger, ISet<String> readOnlyInputs, BlockNature? nature, IMap<String, PortRole> roles, bool dynInIndex, IList<DynInputs> dynInMore
});




}
/// @nodoc
class _$NodeTypeCopyWithImpl<$Res>
    implements $NodeTypeCopyWith<$Res> {
  _$NodeTypeCopyWithImpl(this._self, this._then);

  final NodeType _self;
  final $Res Function(NodeType) _then;

/// Create a copy of NodeType
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? type = null,Object? category = null,Object? knownCategory = freezed,Object? description = null,Object? inputs = null,Object? outputs = null,Object? knownInputs = null,Object? knownOutputs = null,Object? dynInParam = freezed,Object? dynInPrefix = null,Object? dynInDefaults = null,Object? dynOutParam = freezed,Object? dynOutPrefix = null,Object? dynOutDefaults = null,Object? params = null,Object? portTypes = null,Object? echoInputs = freezed,Object? takesValues = null,Object? dynInKeys = null,Object? trigger = null,Object? readOnlyInputs = null,Object? nature = freezed,Object? roles = null,Object? dynInIndex = null,Object? dynInMore = null,}) {
  return _then(NodeType(
type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as BlockType,category: null == category ? _self.category : category // ignore: cast_nullable_to_non_nullable
as String,knownCategory: freezed == knownCategory ? _self.knownCategory : knownCategory // ignore: cast_nullable_to_non_nullable
as BlockCategory?,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,inputs: null == inputs ? _self.inputs : inputs // ignore: cast_nullable_to_non_nullable
as IList<String>,outputs: null == outputs ? _self.outputs : outputs // ignore: cast_nullable_to_non_nullable
as IList<String>,knownInputs: null == knownInputs ? _self.knownInputs : knownInputs // ignore: cast_nullable_to_non_nullable
as IMap<String, EnginePort>,knownOutputs: null == knownOutputs ? _self.knownOutputs : knownOutputs // ignore: cast_nullable_to_non_nullable
as IMap<String, EnginePort>,dynInParam: freezed == dynInParam ? _self.dynInParam : dynInParam // ignore: cast_nullable_to_non_nullable
as String?,dynInPrefix: null == dynInPrefix ? _self.dynInPrefix : dynInPrefix // ignore: cast_nullable_to_non_nullable
as String,dynInDefaults: null == dynInDefaults ? _self.dynInDefaults : dynInDefaults // ignore: cast_nullable_to_non_nullable
as IList<String>,dynOutParam: freezed == dynOutParam ? _self.dynOutParam : dynOutParam // ignore: cast_nullable_to_non_nullable
as String?,dynOutPrefix: null == dynOutPrefix ? _self.dynOutPrefix : dynOutPrefix // ignore: cast_nullable_to_non_nullable
as String,dynOutDefaults: null == dynOutDefaults ? _self.dynOutDefaults : dynOutDefaults // ignore: cast_nullable_to_non_nullable
as IList<String>,params: null == params ? _self.params : params // ignore: cast_nullable_to_non_nullable
as IList<ParamSpec>,portTypes: null == portTypes ? _self.portTypes : portTypes // ignore: cast_nullable_to_non_nullable
as IMap<String, PortType>,echoInputs: freezed == echoInputs ? _self.echoInputs : echoInputs // ignore: cast_nullable_to_non_nullable
as bool?,takesValues: null == takesValues ? _self.takesValues : takesValues // ignore: cast_nullable_to_non_nullable
as bool,dynInKeys: null == dynInKeys ? _self.dynInKeys : dynInKeys // ignore: cast_nullable_to_non_nullable
as bool,trigger: null == trigger ? _self.trigger : trigger // ignore: cast_nullable_to_non_nullable
as bool,readOnlyInputs: null == readOnlyInputs ? _self.readOnlyInputs : readOnlyInputs // ignore: cast_nullable_to_non_nullable
as ISet<String>,nature: freezed == nature ? _self.nature : nature // ignore: cast_nullable_to_non_nullable
as BlockNature?,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as IMap<String, PortRole>,dynInIndex: null == dynInIndex ? _self.dynInIndex : dynInIndex // ignore: cast_nullable_to_non_nullable
as bool,dynInMore: null == dynInMore ? _self.dynInMore : dynInMore // ignore: cast_nullable_to_non_nullable
as IList<DynInputs>,
  ));
}

}



/// @nodoc


class _NodeType implements NodeType {
  const _NodeType({required this.type, this.category = '', this.knownCategory, this.description = '', this.inputs = const IListConst([]), this.outputs = const IListConst([]), this.knownInputs = const IMapConst({}), this.knownOutputs = const IMapConst({}), this.dynInParam, this.dynInPrefix = '', this.dynInDefaults = const IListConst([]), this.dynOutParam, this.dynOutPrefix = '', this.dynOutDefaults = const IListConst([]), this.params = const IListConst([]), this.portTypes = const IMapConst({}), this.echoInputs, this.takesValues = false, this.dynInKeys = false, this.trigger = false, this.readOnlyInputs = const ISetConst({}), this.nature, this.roles = const IMapConst({}), this.dynInIndex = false, this.dynInMore = const IListConst([])});
  

@override final  BlockType type;
@override@JsonKey() final  String category;
/// [category] as a palette section the editor knows, decoded with the
/// catalog; null for a category the engine adds later (it is drawn by
/// its text, after the known ones).
@override final  BlockCategory? knownCategory;
@override@JsonKey() final  String description;
@override@JsonKey() final  IList<String> inputs;
@override@JsonKey() final  IList<String> outputs;
/// The ports of [inputs] the editor treats in its own way
/// ([EnginePort]), by name, decoded with the catalog. A port with
/// another name is not here; nor are a custom block's ports, which are
/// its author's names.
@override@JsonKey() final  IMap<String, EnginePort> knownInputs;
/// The ports of [outputs] the editor treats in its own way, as
/// [knownInputs].
@override@JsonKey() final  IMap<String, EnginePort> knownOutputs;
/// Ports a parameter adds: `(param, prefix, defaults)`.
@override final  String? dynInParam;
@override@JsonKey() final  String dynInPrefix;
@override@JsonKey() final  IList<String> dynInDefaults;
@override final  String? dynOutParam;
@override@JsonKey() final  String dynOutPrefix;
@override@JsonKey() final  IList<String> dynOutDefaults;
@override@JsonKey() final  IList<ParamSpec> params;
/// The type of each port (ADR 0038 §2), by port name.
@override@JsonKey() final  IMap<String, PortType> portTypes;
/// Whether inputs repeat as outputs named like them (ADR 0038 §1); null
/// when the catalog does not say.
@override final  bool? echoInputs;
/// Whether its operand inputs (`in`, the variable inputs) take a typed
/// constant in the node's config `values` (catalog `values: true`, ADR
/// 0038 §7).
@override@JsonKey() final  bool takesValues;
/// The parameter behind the variable inputs is a map and its keys name
/// the ports (catalog `dyn_inputs.keys`, ADR 0040 §2: `invoke.args` →
/// `arg.<name>`).
@override@JsonKey() final  bool dynInKeys;
/// `dataflows/<id>` ▸ `trigger {node}` runs a node of this type once
/// (catalog `trigger: true`, ADR 0040 §2).
@override@JsonKey() final  bool trigger;
/// A custom block's inputs that only the block itself feeds (spec 06
/// 0.2.44, `read_only`): an instance takes no wire and no constant
/// into them; their echo may still be read.
@override@JsonKey() final  ISet<String> readOnlyInputs;
/// A trigger block, a binding block or both (catalog `kind`, spec 06
/// 0.2.46); null when the catalog does not say (an older engine).
@override final  BlockNature? nature;
/// The ports that fire and the outputs that send events, by port
/// name (catalog `roles`, ADR 0077 §2). Empty on an older engine.
@override@JsonKey() final  IMap<String, PortRole> roles;
/// The entries' numbers name the variable inputs
/// (`dyn_inputs.index`: `conditions` → `value.<n>`).
@override@JsonKey() final  bool dynInIndex;
/// More families of input ports (`dyn_inputs_more`).
@override@JsonKey() final  IList<DynInputs> dynInMore;

/// Create a copy of NodeType
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$NodeTypeCopyWith<_NodeType> get copyWith => __$NodeTypeCopyWithImpl<_NodeType>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _NodeType&&(identical(other.type, type) || other.type == type)&&(identical(other.category, category) || other.category == category)&&(identical(other.knownCategory, knownCategory) || other.knownCategory == knownCategory)&&(identical(other.description, description) || other.description == description)&&const DeepCollectionEquality().equals(other.inputs, inputs)&&const DeepCollectionEquality().equals(other.outputs, outputs)&&(identical(other.knownInputs, knownInputs) || other.knownInputs == knownInputs)&&(identical(other.knownOutputs, knownOutputs) || other.knownOutputs == knownOutputs)&&(identical(other.dynInParam, dynInParam) || other.dynInParam == dynInParam)&&(identical(other.dynInPrefix, dynInPrefix) || other.dynInPrefix == dynInPrefix)&&const DeepCollectionEquality().equals(other.dynInDefaults, dynInDefaults)&&(identical(other.dynOutParam, dynOutParam) || other.dynOutParam == dynOutParam)&&(identical(other.dynOutPrefix, dynOutPrefix) || other.dynOutPrefix == dynOutPrefix)&&const DeepCollectionEquality().equals(other.dynOutDefaults, dynOutDefaults)&&const DeepCollectionEquality().equals(other.params, params)&&(identical(other.portTypes, portTypes) || other.portTypes == portTypes)&&(identical(other.echoInputs, echoInputs) || other.echoInputs == echoInputs)&&(identical(other.takesValues, takesValues) || other.takesValues == takesValues)&&(identical(other.dynInKeys, dynInKeys) || other.dynInKeys == dynInKeys)&&(identical(other.trigger, trigger) || other.trigger == trigger)&&const DeepCollectionEquality().equals(other.readOnlyInputs, readOnlyInputs)&&(identical(other.nature, nature) || other.nature == nature)&&(identical(other.roles, roles) || other.roles == roles)&&(identical(other.dynInIndex, dynInIndex) || other.dynInIndex == dynInIndex)&&const DeepCollectionEquality().equals(other.dynInMore, dynInMore));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,type,category,knownCategory,description,const DeepCollectionEquality().hash(inputs),const DeepCollectionEquality().hash(outputs),knownInputs,knownOutputs,dynInParam,dynInPrefix,const DeepCollectionEquality().hash(dynInDefaults),dynOutParam,dynOutPrefix,const DeepCollectionEquality().hash(dynOutDefaults),const DeepCollectionEquality().hash(params),portTypes,echoInputs,takesValues,dynInKeys,trigger,const DeepCollectionEquality().hash(readOnlyInputs),nature,roles,dynInIndex,const DeepCollectionEquality().hash(dynInMore)]);
}

@override
String toString() {
    return 'NodeType(type: $type, category: $category, knownCategory: $knownCategory, description: $description, inputs: $inputs, outputs: $outputs, knownInputs: $knownInputs, knownOutputs: $knownOutputs, dynInParam: $dynInParam, dynInPrefix: $dynInPrefix, dynInDefaults: $dynInDefaults, dynOutParam: $dynOutParam, dynOutPrefix: $dynOutPrefix, dynOutDefaults: $dynOutDefaults, params: $params, portTypes: $portTypes, echoInputs: $echoInputs, takesValues: $takesValues, dynInKeys: $dynInKeys, trigger: $trigger, readOnlyInputs: $readOnlyInputs, nature: $nature, roles: $roles, dynInIndex: $dynInIndex, dynInMore: $dynInMore)';
}


}

/// @nodoc
abstract mixin class _$NodeTypeCopyWith<$Res> implements $NodeTypeCopyWith<$Res> {
  factory _$NodeTypeCopyWith(_NodeType value, $Res Function(_NodeType) _then) = __$NodeTypeCopyWithImpl;
@override @useResult
$Res call({
 BlockType type, String category, BlockCategory? knownCategory, String description, IList<String> inputs, IList<String> outputs, IMap<String, EnginePort> knownInputs, IMap<String, EnginePort> knownOutputs, String? dynInParam, String dynInPrefix, IList<String> dynInDefaults, String? dynOutParam, String dynOutPrefix, IList<String> dynOutDefaults, IList<ParamSpec> params, IMap<String, PortType> portTypes, bool? echoInputs, bool takesValues, bool dynInKeys, bool trigger, ISet<String> readOnlyInputs, BlockNature? nature, IMap<String, PortRole> roles, bool dynInIndex, IList<DynInputs> dynInMore
});




}
/// @nodoc
class __$NodeTypeCopyWithImpl<$Res>
    implements _$NodeTypeCopyWith<$Res> {
  __$NodeTypeCopyWithImpl(this._self, this._then);

  final _NodeType _self;
  final $Res Function(_NodeType) _then;

/// Create a copy of NodeType
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? type = null,Object? category = null,Object? knownCategory = freezed,Object? description = null,Object? inputs = null,Object? outputs = null,Object? knownInputs = null,Object? knownOutputs = null,Object? dynInParam = freezed,Object? dynInPrefix = null,Object? dynInDefaults = null,Object? dynOutParam = freezed,Object? dynOutPrefix = null,Object? dynOutDefaults = null,Object? params = null,Object? portTypes = null,Object? echoInputs = freezed,Object? takesValues = null,Object? dynInKeys = null,Object? trigger = null,Object? readOnlyInputs = null,Object? nature = freezed,Object? roles = null,Object? dynInIndex = null,Object? dynInMore = null,}) {
  return _then(_NodeType(
type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as BlockType,category: null == category ? _self.category : category // ignore: cast_nullable_to_non_nullable
as String,knownCategory: freezed == knownCategory ? _self.knownCategory : knownCategory // ignore: cast_nullable_to_non_nullable
as BlockCategory?,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,inputs: null == inputs ? _self.inputs : inputs // ignore: cast_nullable_to_non_nullable
as IList<String>,outputs: null == outputs ? _self.outputs : outputs // ignore: cast_nullable_to_non_nullable
as IList<String>,knownInputs: null == knownInputs ? _self.knownInputs : knownInputs // ignore: cast_nullable_to_non_nullable
as IMap<String, EnginePort>,knownOutputs: null == knownOutputs ? _self.knownOutputs : knownOutputs // ignore: cast_nullable_to_non_nullable
as IMap<String, EnginePort>,dynInParam: freezed == dynInParam ? _self.dynInParam : dynInParam // ignore: cast_nullable_to_non_nullable
as String?,dynInPrefix: null == dynInPrefix ? _self.dynInPrefix : dynInPrefix // ignore: cast_nullable_to_non_nullable
as String,dynInDefaults: null == dynInDefaults ? _self.dynInDefaults : dynInDefaults // ignore: cast_nullable_to_non_nullable
as IList<String>,dynOutParam: freezed == dynOutParam ? _self.dynOutParam : dynOutParam // ignore: cast_nullable_to_non_nullable
as String?,dynOutPrefix: null == dynOutPrefix ? _self.dynOutPrefix : dynOutPrefix // ignore: cast_nullable_to_non_nullable
as String,dynOutDefaults: null == dynOutDefaults ? _self.dynOutDefaults : dynOutDefaults // ignore: cast_nullable_to_non_nullable
as IList<String>,params: null == params ? _self.params : params // ignore: cast_nullable_to_non_nullable
as IList<ParamSpec>,portTypes: null == portTypes ? _self.portTypes : portTypes // ignore: cast_nullable_to_non_nullable
as IMap<String, PortType>,echoInputs: freezed == echoInputs ? _self.echoInputs : echoInputs // ignore: cast_nullable_to_non_nullable
as bool?,takesValues: null == takesValues ? _self.takesValues : takesValues // ignore: cast_nullable_to_non_nullable
as bool,dynInKeys: null == dynInKeys ? _self.dynInKeys : dynInKeys // ignore: cast_nullable_to_non_nullable
as bool,trigger: null == trigger ? _self.trigger : trigger // ignore: cast_nullable_to_non_nullable
as bool,readOnlyInputs: null == readOnlyInputs ? _self.readOnlyInputs : readOnlyInputs // ignore: cast_nullable_to_non_nullable
as ISet<String>,nature: freezed == nature ? _self.nature : nature // ignore: cast_nullable_to_non_nullable
as BlockNature?,roles: null == roles ? _self.roles : roles // ignore: cast_nullable_to_non_nullable
as IMap<String, PortRole>,dynInIndex: null == dynInIndex ? _self.dynInIndex : dynInIndex // ignore: cast_nullable_to_non_nullable
as bool,dynInMore: null == dynInMore ? _self.dynInMore : dynInMore // ignore: cast_nullable_to_non_nullable
as IList<DynInputs>,
  ));
}


}

// dart format on
