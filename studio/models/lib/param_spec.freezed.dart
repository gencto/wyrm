// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'param_spec.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ParamSpec {

 String get name; String? get display;/// Its type (spec 02 `TypeCode`); a parameter with choices is
/// [TypeCode.enum_].
 TypeCode get type; bool get required;/// Its default, as the JSON the catalog or the meta gives; null when
/// it has none.
 JsonValue? get defaultValue; num? get min; num? get max; IList<String> get choices;/// How a form edits it (spec 02 `editor`); null for none, for a
/// secret (`secret` says it) and for an editor this Studio does not
/// know (a UI ignores those, spec 02).
 ParamEditor? get editor; bool get secret; String? get description;/// An explicit `null` clears it (spec 02 0.2.38 `clears`: a field of an
/// `edit` the link can take away); a form offers *Clear* here only.
 bool get clears;/// The input port that feeds it (`in.<name>`, ADR 0038 §2); null when
/// the catalog does not say or it has none.
 String? get port;/// Whether it repeats as an output named like it (ADR 0038 §1); null
/// when the catalog does not say.
 bool? get echo;/// The parameter that holds this field's scope (catalog
/// `params[].scope`, ADR 0040 §1: `key` → `key_scope`): a key from the
/// field's port is read only inside it.
 String? get scope;/// The config key the flow editor knows this parameter as, decoded
/// from [name] with the catalog (`dataflows` ▸ `node_types`); null for
/// any other parameter, and for a parameter that is no flow node's.
 BlockCfgKey? get key;/// Its [description] is a warning to confirm before it is turned on
/// (the catalog writes it as `WARNING: …`: `run_on_start`, ADR 0040
/// §2), decoded with the catalog.
 bool get warns;/// How the flow catalog asks it to be picked (spec 06 0.2.46: a
/// column of a table, several columns, a block of the flow).
 FieldHint? get hint;/// The keys of its entries when it is a list of maps (`items`).
 IList<ItemSpec> get items;/// How the keys and the values of a map parameter are picked
/// (`keys`, `values`: `cells` names columns).
 FieldHint? get keysHint; FieldHint? get valuesHint;/// Usual values of a text that takes any (`suggestions`).
 IList<String> get suggestions;
/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ParamSpecCopyWith<ParamSpec> get copyWith => _$ParamSpecCopyWithImpl<ParamSpec>(this as ParamSpec, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ParamSpec;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ParamSpec&&(identical(other.name, _this.name) || other.name == _this.name)&&(identical(other.display, _this.display) || other.display == _this.display)&&(identical(other.type, _this.type) || other.type == _this.type)&&(identical(other.required, _this.required) || other.required == _this.required)&&(identical(other.defaultValue, _this.defaultValue) || other.defaultValue == _this.defaultValue)&&(identical(other.min, _this.min) || other.min == _this.min)&&(identical(other.max, _this.max) || other.max == _this.max)&&const DeepCollectionEquality().equals(other.choices, _this.choices)&&(identical(other.editor, _this.editor) || other.editor == _this.editor)&&(identical(other.secret, _this.secret) || other.secret == _this.secret)&&(identical(other.description, _this.description) || other.description == _this.description)&&(identical(other.clears, _this.clears) || other.clears == _this.clears)&&(identical(other.port, _this.port) || other.port == _this.port)&&(identical(other.echo, _this.echo) || other.echo == _this.echo)&&(identical(other.scope, _this.scope) || other.scope == _this.scope)&&(identical(other.key, _this.key) || other.key == _this.key)&&(identical(other.warns, _this.warns) || other.warns == _this.warns)&&(identical(other.hint, _this.hint) || other.hint == _this.hint)&&const DeepCollectionEquality().equals(other.items, _this.items)&&(identical(other.keysHint, _this.keysHint) || other.keysHint == _this.keysHint)&&(identical(other.valuesHint, _this.valuesHint) || other.valuesHint == _this.valuesHint)&&const DeepCollectionEquality().equals(other.suggestions, _this.suggestions));
}


@override
int get hashCode {
  final _this = this as ParamSpec;
  return Object.hashAll([runtimeType,_this.name,_this.display,_this.type,_this.required,_this.defaultValue,_this.min,_this.max,const DeepCollectionEquality().hash(_this.choices),_this.editor,_this.secret,_this.description,_this.clears,_this.port,_this.echo,_this.scope,_this.key,_this.warns,_this.hint,const DeepCollectionEquality().hash(_this.items),_this.keysHint,_this.valuesHint,const DeepCollectionEquality().hash(_this.suggestions)]);
}

@override
String toString() {
  final _this = this as ParamSpec;
  return 'ParamSpec(name: ${_this.name}, display: ${_this.display}, type: ${_this.type}, required: ${_this.required}, defaultValue: ${_this.defaultValue}, min: ${_this.min}, max: ${_this.max}, choices: ${_this.choices}, editor: ${_this.editor}, secret: ${_this.secret}, description: ${_this.description}, clears: ${_this.clears}, port: ${_this.port}, echo: ${_this.echo}, scope: ${_this.scope}, key: ${_this.key}, warns: ${_this.warns}, hint: ${_this.hint}, items: ${_this.items}, keysHint: ${_this.keysHint}, valuesHint: ${_this.valuesHint}, suggestions: ${_this.suggestions})';
}


}

/// @nodoc
abstract mixin class $ParamSpecCopyWith<$Res>  {
  factory $ParamSpecCopyWith(ParamSpec value, $Res Function(ParamSpec) _then) = _$ParamSpecCopyWithImpl;
@useResult
$Res call({
 String name, String? display, TypeCode type, bool required, JsonValue? defaultValue, num? min, num? max, IList<String> choices, ParamEditor? editor, bool secret, String? description, bool clears, String? port, bool? echo, String? scope, BlockCfgKey? key, bool warns, FieldHint? hint, IList<ItemSpec> items, FieldHint? keysHint, FieldHint? valuesHint, IList<String> suggestions
});


$FieldHintCopyWith<$Res>? get hint;$FieldHintCopyWith<$Res>? get keysHint;$FieldHintCopyWith<$Res>? get valuesHint;

}
/// @nodoc
class _$ParamSpecCopyWithImpl<$Res>
    implements $ParamSpecCopyWith<$Res> {
  _$ParamSpecCopyWithImpl(this._self, this._then);

  final ParamSpec _self;
  final $Res Function(ParamSpec) _then;

/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? name = null,Object? display = freezed,Object? type = null,Object? required = null,Object? defaultValue = freezed,Object? min = freezed,Object? max = freezed,Object? choices = null,Object? editor = freezed,Object? secret = null,Object? description = freezed,Object? clears = null,Object? port = freezed,Object? echo = freezed,Object? scope = freezed,Object? key = freezed,Object? warns = null,Object? hint = freezed,Object? items = null,Object? keysHint = freezed,Object? valuesHint = freezed,Object? suggestions = null,}) {
  return _then(ParamSpec(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,display: freezed == display ? _self.display : display // ignore: cast_nullable_to_non_nullable
as String?,type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as TypeCode,required: null == required ? _self.required : required // ignore: cast_nullable_to_non_nullable
as bool,defaultValue: freezed == defaultValue ? _self.defaultValue : defaultValue // ignore: cast_nullable_to_non_nullable
as JsonValue?,min: freezed == min ? _self.min : min // ignore: cast_nullable_to_non_nullable
as num?,max: freezed == max ? _self.max : max // ignore: cast_nullable_to_non_nullable
as num?,choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<String>,editor: freezed == editor ? _self.editor : editor // ignore: cast_nullable_to_non_nullable
as ParamEditor?,secret: null == secret ? _self.secret : secret // ignore: cast_nullable_to_non_nullable
as bool,description: freezed == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String?,clears: null == clears ? _self.clears : clears // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as String?,echo: freezed == echo ? _self.echo : echo // ignore: cast_nullable_to_non_nullable
as bool?,scope: freezed == scope ? _self.scope : scope // ignore: cast_nullable_to_non_nullable
as String?,key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as BlockCfgKey?,warns: null == warns ? _self.warns : warns // ignore: cast_nullable_to_non_nullable
as bool,hint: freezed == hint ? _self.hint : hint // ignore: cast_nullable_to_non_nullable
as FieldHint?,items: null == items ? _self.items : items // ignore: cast_nullable_to_non_nullable
as IList<ItemSpec>,keysHint: freezed == keysHint ? _self.keysHint : keysHint // ignore: cast_nullable_to_non_nullable
as FieldHint?,valuesHint: freezed == valuesHint ? _self.valuesHint : valuesHint // ignore: cast_nullable_to_non_nullable
as FieldHint?,suggestions: null == suggestions ? _self.suggestions : suggestions // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}
/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FieldHintCopyWith<$Res>? get hint {
    if (_self.hint == null) {
    return null;
  }

  return $FieldHintCopyWith<$Res>(_self.hint!, (value) {
    return _then(_self.copyWith(hint: value));
  });
}/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FieldHintCopyWith<$Res>? get keysHint {
    if (_self.keysHint == null) {
    return null;
  }

  return $FieldHintCopyWith<$Res>(_self.keysHint!, (value) {
    return _then(_self.copyWith(keysHint: value));
  });
}/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FieldHintCopyWith<$Res>? get valuesHint {
    if (_self.valuesHint == null) {
    return null;
  }

  return $FieldHintCopyWith<$Res>(_self.valuesHint!, (value) {
    return _then(_self.copyWith(valuesHint: value));
  });
}
}



/// @nodoc


class _ParamSpec implements ParamSpec {
  const _ParamSpec({required this.name, this.display, this.type = TypeCode.string, this.required = false, this.defaultValue, this.min, this.max, this.choices = const IListConst([]), this.editor, this.secret = false, this.description, this.clears = false, this.port, this.echo, this.scope, this.key, this.warns = false, this.hint, this.items = const IListConst([]), this.keysHint, this.valuesHint, this.suggestions = const IListConst([])});
  

@override final  String name;
@override final  String? display;
/// Its type (spec 02 `TypeCode`); a parameter with choices is
/// [TypeCode.enum_].
@override@JsonKey() final  TypeCode type;
@override@JsonKey() final  bool required;
/// Its default, as the JSON the catalog or the meta gives; null when
/// it has none.
@override final  JsonValue? defaultValue;
@override final  num? min;
@override final  num? max;
@override@JsonKey() final  IList<String> choices;
/// How a form edits it (spec 02 `editor`); null for none, for a
/// secret (`secret` says it) and for an editor this Studio does not
/// know (a UI ignores those, spec 02).
@override final  ParamEditor? editor;
@override@JsonKey() final  bool secret;
@override final  String? description;
/// An explicit `null` clears it (spec 02 0.2.38 `clears`: a field of an
/// `edit` the link can take away); a form offers *Clear* here only.
@override@JsonKey() final  bool clears;
/// The input port that feeds it (`in.<name>`, ADR 0038 §2); null when
/// the catalog does not say or it has none.
@override final  String? port;
/// Whether it repeats as an output named like it (ADR 0038 §1); null
/// when the catalog does not say.
@override final  bool? echo;
/// The parameter that holds this field's scope (catalog
/// `params[].scope`, ADR 0040 §1: `key` → `key_scope`): a key from the
/// field's port is read only inside it.
@override final  String? scope;
/// The config key the flow editor knows this parameter as, decoded
/// from [name] with the catalog (`dataflows` ▸ `node_types`); null for
/// any other parameter, and for a parameter that is no flow node's.
@override final  BlockCfgKey? key;
/// Its [description] is a warning to confirm before it is turned on
/// (the catalog writes it as `WARNING: …`: `run_on_start`, ADR 0040
/// §2), decoded with the catalog.
@override@JsonKey() final  bool warns;
/// How the flow catalog asks it to be picked (spec 06 0.2.46: a
/// column of a table, several columns, a block of the flow).
@override final  FieldHint? hint;
/// The keys of its entries when it is a list of maps (`items`).
@override@JsonKey() final  IList<ItemSpec> items;
/// How the keys and the values of a map parameter are picked
/// (`keys`, `values`: `cells` names columns).
@override final  FieldHint? keysHint;
@override final  FieldHint? valuesHint;
/// Usual values of a text that takes any (`suggestions`).
@override@JsonKey() final  IList<String> suggestions;

/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ParamSpecCopyWith<_ParamSpec> get copyWith => __$ParamSpecCopyWithImpl<_ParamSpec>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ParamSpec&&(identical(other.name, name) || other.name == name)&&(identical(other.display, display) || other.display == display)&&(identical(other.type, type) || other.type == type)&&(identical(other.required, required) || other.required == required)&&(identical(other.defaultValue, defaultValue) || other.defaultValue == defaultValue)&&(identical(other.min, min) || other.min == min)&&(identical(other.max, max) || other.max == max)&&const DeepCollectionEquality().equals(other.choices, choices)&&(identical(other.editor, editor) || other.editor == editor)&&(identical(other.secret, secret) || other.secret == secret)&&(identical(other.description, description) || other.description == description)&&(identical(other.clears, clears) || other.clears == clears)&&(identical(other.port, port) || other.port == port)&&(identical(other.echo, echo) || other.echo == echo)&&(identical(other.scope, scope) || other.scope == scope)&&(identical(other.key, key) || other.key == key)&&(identical(other.warns, warns) || other.warns == warns)&&(identical(other.hint, hint) || other.hint == hint)&&const DeepCollectionEquality().equals(other.items, items)&&(identical(other.keysHint, keysHint) || other.keysHint == keysHint)&&(identical(other.valuesHint, valuesHint) || other.valuesHint == valuesHint)&&const DeepCollectionEquality().equals(other.suggestions, suggestions));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,name,display,type,required,defaultValue,min,max,const DeepCollectionEquality().hash(choices),editor,secret,description,clears,port,echo,scope,key,warns,hint,const DeepCollectionEquality().hash(items),keysHint,valuesHint,const DeepCollectionEquality().hash(suggestions)]);
}

@override
String toString() {
    return 'ParamSpec(name: $name, display: $display, type: $type, required: $required, defaultValue: $defaultValue, min: $min, max: $max, choices: $choices, editor: $editor, secret: $secret, description: $description, clears: $clears, port: $port, echo: $echo, scope: $scope, key: $key, warns: $warns, hint: $hint, items: $items, keysHint: $keysHint, valuesHint: $valuesHint, suggestions: $suggestions)';
}


}

/// @nodoc
abstract mixin class _$ParamSpecCopyWith<$Res> implements $ParamSpecCopyWith<$Res> {
  factory _$ParamSpecCopyWith(_ParamSpec value, $Res Function(_ParamSpec) _then) = __$ParamSpecCopyWithImpl;
@override @useResult
$Res call({
 String name, String? display, TypeCode type, bool required, JsonValue? defaultValue, num? min, num? max, IList<String> choices, ParamEditor? editor, bool secret, String? description, bool clears, String? port, bool? echo, String? scope, BlockCfgKey? key, bool warns, FieldHint? hint, IList<ItemSpec> items, FieldHint? keysHint, FieldHint? valuesHint, IList<String> suggestions
});


@override $FieldHintCopyWith<$Res>? get hint;@override $FieldHintCopyWith<$Res>? get keysHint;@override $FieldHintCopyWith<$Res>? get valuesHint;

}
/// @nodoc
class __$ParamSpecCopyWithImpl<$Res>
    implements _$ParamSpecCopyWith<$Res> {
  __$ParamSpecCopyWithImpl(this._self, this._then);

  final _ParamSpec _self;
  final $Res Function(_ParamSpec) _then;

/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? name = null,Object? display = freezed,Object? type = null,Object? required = null,Object? defaultValue = freezed,Object? min = freezed,Object? max = freezed,Object? choices = null,Object? editor = freezed,Object? secret = null,Object? description = freezed,Object? clears = null,Object? port = freezed,Object? echo = freezed,Object? scope = freezed,Object? key = freezed,Object? warns = null,Object? hint = freezed,Object? items = null,Object? keysHint = freezed,Object? valuesHint = freezed,Object? suggestions = null,}) {
  return _then(_ParamSpec(
name: null == name ? _self.name : name // ignore: cast_nullable_to_non_nullable
as String,display: freezed == display ? _self.display : display // ignore: cast_nullable_to_non_nullable
as String?,type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as TypeCode,required: null == required ? _self.required : required // ignore: cast_nullable_to_non_nullable
as bool,defaultValue: freezed == defaultValue ? _self.defaultValue : defaultValue // ignore: cast_nullable_to_non_nullable
as JsonValue?,min: freezed == min ? _self.min : min // ignore: cast_nullable_to_non_nullable
as num?,max: freezed == max ? _self.max : max // ignore: cast_nullable_to_non_nullable
as num?,choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<String>,editor: freezed == editor ? _self.editor : editor // ignore: cast_nullable_to_non_nullable
as ParamEditor?,secret: null == secret ? _self.secret : secret // ignore: cast_nullable_to_non_nullable
as bool,description: freezed == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String?,clears: null == clears ? _self.clears : clears // ignore: cast_nullable_to_non_nullable
as bool,port: freezed == port ? _self.port : port // ignore: cast_nullable_to_non_nullable
as String?,echo: freezed == echo ? _self.echo : echo // ignore: cast_nullable_to_non_nullable
as bool?,scope: freezed == scope ? _self.scope : scope // ignore: cast_nullable_to_non_nullable
as String?,key: freezed == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as BlockCfgKey?,warns: null == warns ? _self.warns : warns // ignore: cast_nullable_to_non_nullable
as bool,hint: freezed == hint ? _self.hint : hint // ignore: cast_nullable_to_non_nullable
as FieldHint?,items: null == items ? _self.items : items // ignore: cast_nullable_to_non_nullable
as IList<ItemSpec>,keysHint: freezed == keysHint ? _self.keysHint : keysHint // ignore: cast_nullable_to_non_nullable
as FieldHint?,valuesHint: freezed == valuesHint ? _self.valuesHint : valuesHint // ignore: cast_nullable_to_non_nullable
as FieldHint?,suggestions: null == suggestions ? _self.suggestions : suggestions // ignore: cast_nullable_to_non_nullable
as IList<String>,
  ));
}

/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FieldHintCopyWith<$Res>? get hint {
    if (_self.hint == null) {
    return null;
  }

  return $FieldHintCopyWith<$Res>(_self.hint!, (value) {
    return _then(_self.copyWith(hint: value));
  });
}/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FieldHintCopyWith<$Res>? get keysHint {
    if (_self.keysHint == null) {
    return null;
  }

  return $FieldHintCopyWith<$Res>(_self.keysHint!, (value) {
    return _then(_self.copyWith(keysHint: value));
  });
}/// Create a copy of ParamSpec
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FieldHintCopyWith<$Res>? get valuesHint {
    if (_self.valuesHint == null) {
    return null;
  }

  return $FieldHintCopyWith<$Res>(_self.valuesHint!, (value) {
    return _then(_self.copyWith(valuesHint: value));
  });
}
}

// dart format on
