// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'item_spec.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ItemSpec {

 String get key; TypeCode get type; bool get required; String get description;/// How the key's value is picked (`editor: column`, `of`).
 FieldHint? get hint; IList<String> get choices;/// The [choices] that suit a kind of value, by kind (`number`,
/// `text`, `bool`, `time`, `any`): the operators of a condition.
 IMap<String, IList<String>> get groups;/// The [choices] that take no value (`is_empty`, `is_true`).
 ISet<String> get noValue;
/// Create a copy of ItemSpec
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ItemSpecCopyWith<ItemSpec> get copyWith => _$ItemSpecCopyWithImpl<ItemSpec>(this as ItemSpec, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ItemSpec;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ItemSpec&&(identical(other.key, _this.key) || other.key == _this.key)&&(identical(other.type, _this.type) || other.type == _this.type)&&(identical(other.required, _this.required) || other.required == _this.required)&&(identical(other.description, _this.description) || other.description == _this.description)&&(identical(other.hint, _this.hint) || other.hint == _this.hint)&&const DeepCollectionEquality().equals(other.choices, _this.choices)&&(identical(other.groups, _this.groups) || other.groups == _this.groups)&&const DeepCollectionEquality().equals(other.noValue, _this.noValue));
}


@override
int get hashCode {
  final _this = this as ItemSpec;
  return Object.hash(runtimeType,_this.key,_this.type,_this.required,_this.description,_this.hint,const DeepCollectionEquality().hash(_this.choices),_this.groups,const DeepCollectionEquality().hash(_this.noValue));
}

@override
String toString() {
  final _this = this as ItemSpec;
  return 'ItemSpec(key: ${_this.key}, type: ${_this.type}, required: ${_this.required}, description: ${_this.description}, hint: ${_this.hint}, choices: ${_this.choices}, groups: ${_this.groups}, noValue: ${_this.noValue})';
}


}

/// @nodoc
abstract mixin class $ItemSpecCopyWith<$Res>  {
  factory $ItemSpecCopyWith(ItemSpec value, $Res Function(ItemSpec) _then) = _$ItemSpecCopyWithImpl;
@useResult
$Res call({
 String key, TypeCode type, bool required, String description, FieldHint? hint, IList<String> choices, IMap<String, IList<String>> groups, ISet<String> noValue
});


$FieldHintCopyWith<$Res>? get hint;

}
/// @nodoc
class _$ItemSpecCopyWithImpl<$Res>
    implements $ItemSpecCopyWith<$Res> {
  _$ItemSpecCopyWithImpl(this._self, this._then);

  final ItemSpec _self;
  final $Res Function(ItemSpec) _then;

/// Create a copy of ItemSpec
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? key = null,Object? type = null,Object? required = null,Object? description = null,Object? hint = freezed,Object? choices = null,Object? groups = null,Object? noValue = null,}) {
  return _then(ItemSpec(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as TypeCode,required: null == required ? _self.required : required // ignore: cast_nullable_to_non_nullable
as bool,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,hint: freezed == hint ? _self.hint : hint // ignore: cast_nullable_to_non_nullable
as FieldHint?,choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<String>,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<String>>,noValue: null == noValue ? _self.noValue : noValue // ignore: cast_nullable_to_non_nullable
as ISet<String>,
  ));
}
/// Create a copy of ItemSpec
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
}
}



/// @nodoc


class _ItemSpec implements ItemSpec {
  const _ItemSpec({required this.key, this.type = TypeCode.string, this.required = false, this.description = '', this.hint, this.choices = const IListConst([]), this.groups = const IMapConst({}), this.noValue = const ISetConst({})});
  

@override final  String key;
@override@JsonKey() final  TypeCode type;
@override@JsonKey() final  bool required;
@override@JsonKey() final  String description;
/// How the key's value is picked (`editor: column`, `of`).
@override final  FieldHint? hint;
@override@JsonKey() final  IList<String> choices;
/// The [choices] that suit a kind of value, by kind (`number`,
/// `text`, `bool`, `time`, `any`): the operators of a condition.
@override@JsonKey() final  IMap<String, IList<String>> groups;
/// The [choices] that take no value (`is_empty`, `is_true`).
@override@JsonKey() final  ISet<String> noValue;

/// Create a copy of ItemSpec
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$ItemSpecCopyWith<_ItemSpec> get copyWith => __$ItemSpecCopyWithImpl<_ItemSpec>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _ItemSpec&&(identical(other.key, key) || other.key == key)&&(identical(other.type, type) || other.type == type)&&(identical(other.required, required) || other.required == required)&&(identical(other.description, description) || other.description == description)&&(identical(other.hint, hint) || other.hint == hint)&&const DeepCollectionEquality().equals(other.choices, choices)&&(identical(other.groups, groups) || other.groups == groups)&&const DeepCollectionEquality().equals(other.noValue, noValue));
}


@override
int get hashCode {
    return Object.hash(runtimeType,key,type,required,description,hint,const DeepCollectionEquality().hash(choices),groups,const DeepCollectionEquality().hash(noValue));
}

@override
String toString() {
    return 'ItemSpec(key: $key, type: $type, required: $required, description: $description, hint: $hint, choices: $choices, groups: $groups, noValue: $noValue)';
}


}

/// @nodoc
abstract mixin class _$ItemSpecCopyWith<$Res> implements $ItemSpecCopyWith<$Res> {
  factory _$ItemSpecCopyWith(_ItemSpec value, $Res Function(_ItemSpec) _then) = __$ItemSpecCopyWithImpl;
@override @useResult
$Res call({
 String key, TypeCode type, bool required, String description, FieldHint? hint, IList<String> choices, IMap<String, IList<String>> groups, ISet<String> noValue
});


@override $FieldHintCopyWith<$Res>? get hint;

}
/// @nodoc
class __$ItemSpecCopyWithImpl<$Res>
    implements _$ItemSpecCopyWith<$Res> {
  __$ItemSpecCopyWithImpl(this._self, this._then);

  final _ItemSpec _self;
  final $Res Function(_ItemSpec) _then;

/// Create a copy of ItemSpec
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? key = null,Object? type = null,Object? required = null,Object? description = null,Object? hint = freezed,Object? choices = null,Object? groups = null,Object? noValue = null,}) {
  return _then(_ItemSpec(
key: null == key ? _self.key : key // ignore: cast_nullable_to_non_nullable
as String,type: null == type ? _self.type : type // ignore: cast_nullable_to_non_nullable
as TypeCode,required: null == required ? _self.required : required // ignore: cast_nullable_to_non_nullable
as bool,description: null == description ? _self.description : description // ignore: cast_nullable_to_non_nullable
as String,hint: freezed == hint ? _self.hint : hint // ignore: cast_nullable_to_non_nullable
as FieldHint?,choices: null == choices ? _self.choices : choices // ignore: cast_nullable_to_non_nullable
as IList<String>,groups: null == groups ? _self.groups : groups // ignore: cast_nullable_to_non_nullable
as IMap<String, IList<String>>,noValue: null == noValue ? _self.noValue : noValue // ignore: cast_nullable_to_non_nullable
as ISet<String>,
  ));
}

/// Create a copy of ItemSpec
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
}
}

// dart format on
