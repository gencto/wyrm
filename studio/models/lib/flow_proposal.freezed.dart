// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'flow_proposal.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$FlowProposal {

 String get id;/// The deployed version it was written on; null: a new flow.
 int? get base;/// The earlier version it brings back.
 int? get restores;/// How many blocks it has.
 int get blocks;/// Everything it writes or invokes.
 IList<FlowTarget> get targets;/// Every key expression it reads.
 IList<String> get sources;/// The definition as it is sent.
 IMap<String, Object?> get def;/// [def] as the flow editor draws it; null when Studio cannot
/// ([unreadable] names the field).
 FlowDraft? get draft;/// The blocks of [draft] whose place the definition gives.
 ISet<String> get placed; String? get unreadable;
/// Create a copy of FlowProposal
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$FlowProposalCopyWith<FlowProposal> get copyWith => _$FlowProposalCopyWithImpl<FlowProposal>(this as FlowProposal, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as FlowProposal;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is FlowProposal&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.base, _this.base) || other.base == _this.base)&&(identical(other.restores, _this.restores) || other.restores == _this.restores)&&(identical(other.blocks, _this.blocks) || other.blocks == _this.blocks)&&const DeepCollectionEquality().equals(other.targets, _this.targets)&&const DeepCollectionEquality().equals(other.sources, _this.sources)&&(identical(other.def, _this.def) || other.def == _this.def)&&(identical(other.draft, _this.draft) || other.draft == _this.draft)&&const DeepCollectionEquality().equals(other.placed, _this.placed)&&(identical(other.unreadable, _this.unreadable) || other.unreadable == _this.unreadable));
}


@override
int get hashCode {
  final _this = this as FlowProposal;
  return Object.hash(runtimeType,_this.id,_this.base,_this.restores,_this.blocks,const DeepCollectionEquality().hash(_this.targets),const DeepCollectionEquality().hash(_this.sources),_this.def,_this.draft,const DeepCollectionEquality().hash(_this.placed),_this.unreadable);
}

@override
String toString() {
  final _this = this as FlowProposal;
  return 'FlowProposal(id: ${_this.id}, base: ${_this.base}, restores: ${_this.restores}, blocks: ${_this.blocks}, targets: ${_this.targets}, sources: ${_this.sources}, def: ${_this.def}, draft: ${_this.draft}, placed: ${_this.placed}, unreadable: ${_this.unreadable})';
}


}

/// @nodoc
abstract mixin class $FlowProposalCopyWith<$Res>  {
  factory $FlowProposalCopyWith(FlowProposal value, $Res Function(FlowProposal) _then) = _$FlowProposalCopyWithImpl;
@useResult
$Res call({
 String id, int? base, int? restores, int blocks, IList<FlowTarget> targets, IList<String> sources, IMap<String, Object?> def, FlowDraft? draft, ISet<String> placed, String? unreadable
});


$FlowDraftCopyWith<$Res>? get draft;

}
/// @nodoc
class _$FlowProposalCopyWithImpl<$Res>
    implements $FlowProposalCopyWith<$Res> {
  _$FlowProposalCopyWithImpl(this._self, this._then);

  final FlowProposal _self;
  final $Res Function(FlowProposal) _then;

/// Create a copy of FlowProposal
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? base = freezed,Object? restores = freezed,Object? blocks = null,Object? targets = null,Object? sources = null,Object? def = null,Object? draft = freezed,Object? placed = null,Object? unreadable = freezed,}) {
  return _then(FlowProposal(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as int?,restores: freezed == restores ? _self.restores : restores // ignore: cast_nullable_to_non_nullable
as int?,blocks: null == blocks ? _self.blocks : blocks // ignore: cast_nullable_to_non_nullable
as int,targets: null == targets ? _self.targets : targets // ignore: cast_nullable_to_non_nullable
as IList<FlowTarget>,sources: null == sources ? _self.sources : sources // ignore: cast_nullable_to_non_nullable
as IList<String>,def: null == def ? _self.def : def // ignore: cast_nullable_to_non_nullable
as IMap<String, Object?>,draft: freezed == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as FlowDraft?,placed: null == placed ? _self.placed : placed // ignore: cast_nullable_to_non_nullable
as ISet<String>,unreadable: freezed == unreadable ? _self.unreadable : unreadable // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}
/// Create a copy of FlowProposal
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get draft {
    if (_self.draft == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.draft!, (value) {
    return _then(_self.copyWith(draft: value));
  });
}
}



/// @nodoc


class _FlowProposal implements FlowProposal {
  const _FlowProposal({required this.id, this.base, this.restores, required this.blocks, this.targets = const IListConst([]), this.sources = const IListConst([]), this.def = const IMapConst({}), this.draft, this.placed = const ISetConst({}), this.unreadable});
  

@override final  String id;
/// The deployed version it was written on; null: a new flow.
@override final  int? base;
/// The earlier version it brings back.
@override final  int? restores;
/// How many blocks it has.
@override final  int blocks;
/// Everything it writes or invokes.
@override@JsonKey() final  IList<FlowTarget> targets;
/// Every key expression it reads.
@override@JsonKey() final  IList<String> sources;
/// The definition as it is sent.
@override@JsonKey() final  IMap<String, Object?> def;
/// [def] as the flow editor draws it; null when Studio cannot
/// ([unreadable] names the field).
@override final  FlowDraft? draft;
/// The blocks of [draft] whose place the definition gives.
@override@JsonKey() final  ISet<String> placed;
@override final  String? unreadable;

/// Create a copy of FlowProposal
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$FlowProposalCopyWith<_FlowProposal> get copyWith => __$FlowProposalCopyWithImpl<_FlowProposal>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _FlowProposal&&(identical(other.id, id) || other.id == id)&&(identical(other.base, base) || other.base == base)&&(identical(other.restores, restores) || other.restores == restores)&&(identical(other.blocks, blocks) || other.blocks == blocks)&&const DeepCollectionEquality().equals(other.targets, targets)&&const DeepCollectionEquality().equals(other.sources, sources)&&(identical(other.def, def) || other.def == def)&&(identical(other.draft, draft) || other.draft == draft)&&const DeepCollectionEquality().equals(other.placed, placed)&&(identical(other.unreadable, unreadable) || other.unreadable == unreadable));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,base,restores,blocks,const DeepCollectionEquality().hash(targets),const DeepCollectionEquality().hash(sources),def,draft,const DeepCollectionEquality().hash(placed),unreadable);
}

@override
String toString() {
    return 'FlowProposal(id: $id, base: $base, restores: $restores, blocks: $blocks, targets: $targets, sources: $sources, def: $def, draft: $draft, placed: $placed, unreadable: $unreadable)';
}


}

/// @nodoc
abstract mixin class _$FlowProposalCopyWith<$Res> implements $FlowProposalCopyWith<$Res> {
  factory _$FlowProposalCopyWith(_FlowProposal value, $Res Function(_FlowProposal) _then) = __$FlowProposalCopyWithImpl;
@override @useResult
$Res call({
 String id, int? base, int? restores, int blocks, IList<FlowTarget> targets, IList<String> sources, IMap<String, Object?> def, FlowDraft? draft, ISet<String> placed, String? unreadable
});


@override $FlowDraftCopyWith<$Res>? get draft;

}
/// @nodoc
class __$FlowProposalCopyWithImpl<$Res>
    implements _$FlowProposalCopyWith<$Res> {
  __$FlowProposalCopyWithImpl(this._self, this._then);

  final _FlowProposal _self;
  final $Res Function(_FlowProposal) _then;

/// Create a copy of FlowProposal
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? base = freezed,Object? restores = freezed,Object? blocks = null,Object? targets = null,Object? sources = null,Object? def = null,Object? draft = freezed,Object? placed = null,Object? unreadable = freezed,}) {
  return _then(_FlowProposal(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,base: freezed == base ? _self.base : base // ignore: cast_nullable_to_non_nullable
as int?,restores: freezed == restores ? _self.restores : restores // ignore: cast_nullable_to_non_nullable
as int?,blocks: null == blocks ? _self.blocks : blocks // ignore: cast_nullable_to_non_nullable
as int,targets: null == targets ? _self.targets : targets // ignore: cast_nullable_to_non_nullable
as IList<FlowTarget>,sources: null == sources ? _self.sources : sources // ignore: cast_nullable_to_non_nullable
as IList<String>,def: null == def ? _self.def : def // ignore: cast_nullable_to_non_nullable
as IMap<String, Object?>,draft: freezed == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as FlowDraft?,placed: null == placed ? _self.placed : placed // ignore: cast_nullable_to_non_nullable
as ISet<String>,unreadable: freezed == unreadable ? _self.unreadable : unreadable // ignore: cast_nullable_to_non_nullable
as String?,
  ));
}

/// Create a copy of FlowProposal
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowDraftCopyWith<$Res>? get draft {
    if (_self.draft == null) {
    return null;
  }

  return $FlowDraftCopyWith<$Res>(_self.draft!, (value) {
    return _then(_self.copyWith(draft: value));
  });
}
}

// dart format on
