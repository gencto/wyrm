// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'peers_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$PeersState {

 IMap<String, Peer> get table; IList<String> get view; SitePick? get selectedPeer;/// The ways data leaves the site (`attr.outputs` of `sys/upstream`,
/// ADR 0056); null when the broker names none (built before it).
 IList<SiteOutput>? get outputs; OutputTree? get outputTree; IList<String>? get watching;
/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PeersStateCopyWith<PeersState> get copyWith => _$PeersStateCopyWithImpl<PeersState>(this as PeersState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as PeersState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is PeersState&&(identical(other.table, _this.table) || other.table == _this.table)&&const DeepCollectionEquality().equals(other.view, _this.view)&&(identical(other.selectedPeer, _this.selectedPeer) || other.selectedPeer == _this.selectedPeer)&&const DeepCollectionEquality().equals(other.outputs, _this.outputs)&&(identical(other.outputTree, _this.outputTree) || other.outputTree == _this.outputTree)&&const DeepCollectionEquality().equals(other.watching, _this.watching));
}


@override
int get hashCode {
  final _this = this as PeersState;
  return Object.hash(runtimeType,_this.table,const DeepCollectionEquality().hash(_this.view),_this.selectedPeer,const DeepCollectionEquality().hash(_this.outputs),_this.outputTree,const DeepCollectionEquality().hash(_this.watching));
}

@override
String toString() {
  final _this = this as PeersState;
  return 'PeersState(table: ${_this.table}, view: ${_this.view}, selectedPeer: ${_this.selectedPeer}, outputs: ${_this.outputs}, outputTree: ${_this.outputTree}, watching: ${_this.watching})';
}


}

/// @nodoc
abstract mixin class $PeersStateCopyWith<$Res>  {
  factory $PeersStateCopyWith(PeersState value, $Res Function(PeersState) _then) = _$PeersStateCopyWithImpl;
@useResult
$Res call({
 IMap<String, Peer> table, IList<String> view, SitePick? selectedPeer, IList<SiteOutput>? outputs, OutputTree? outputTree, IList<String>? watching
});


$SitePickCopyWith<$Res>? get selectedPeer;$OutputTreeCopyWith<$Res>? get outputTree;

}
/// @nodoc
class _$PeersStateCopyWithImpl<$Res>
    implements $PeersStateCopyWith<$Res> {
  _$PeersStateCopyWithImpl(this._self, this._then);

  final PeersState _self;
  final $Res Function(PeersState) _then;

/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? table = null,Object? view = null,Object? selectedPeer = freezed,Object? outputs = freezed,Object? outputTree = freezed,Object? watching = freezed,}) {
  return _then(PeersState(
table: null == table ? _self.table : table // ignore: cast_nullable_to_non_nullable
as IMap<String, Peer>,view: null == view ? _self.view : view // ignore: cast_nullable_to_non_nullable
as IList<String>,selectedPeer: freezed == selectedPeer ? _self.selectedPeer : selectedPeer // ignore: cast_nullable_to_non_nullable
as SitePick?,outputs: freezed == outputs ? _self.outputs : outputs // ignore: cast_nullable_to_non_nullable
as IList<SiteOutput>?,outputTree: freezed == outputTree ? _self.outputTree : outputTree // ignore: cast_nullable_to_non_nullable
as OutputTree?,watching: freezed == watching ? _self.watching : watching // ignore: cast_nullable_to_non_nullable
as IList<String>?,
  ));
}
/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SitePickCopyWith<$Res>? get selectedPeer {
    if (_self.selectedPeer == null) {
    return null;
  }

  return $SitePickCopyWith<$Res>(_self.selectedPeer!, (value) {
    return _then(_self.copyWith(selectedPeer: value));
  });
}/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$OutputTreeCopyWith<$Res>? get outputTree {
    if (_self.outputTree == null) {
    return null;
  }

  return $OutputTreeCopyWith<$Res>(_self.outputTree!, (value) {
    return _then(_self.copyWith(outputTree: value));
  });
}
}



/// @nodoc


class _PeersState implements PeersState {
  const _PeersState({this.table = const IMapConst({}), this.view = const IListConst([]), this.selectedPeer, this.outputs, this.outputTree, this.watching});
  

@override@JsonKey() final  IMap<String, Peer> table;
@override@JsonKey() final  IList<String> view;
@override final  SitePick? selectedPeer;
/// The ways data leaves the site (`attr.outputs` of `sys/upstream`,
/// ADR 0056); null when the broker names none (built before it).
@override final  IList<SiteOutput>? outputs;
@override final  OutputTree? outputTree;
@override final  IList<String>? watching;

/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$PeersStateCopyWith<_PeersState> get copyWith => __$PeersStateCopyWithImpl<_PeersState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _PeersState&&(identical(other.table, table) || other.table == table)&&const DeepCollectionEquality().equals(other.view, view)&&(identical(other.selectedPeer, selectedPeer) || other.selectedPeer == selectedPeer)&&const DeepCollectionEquality().equals(other.outputs, outputs)&&(identical(other.outputTree, outputTree) || other.outputTree == outputTree)&&const DeepCollectionEquality().equals(other.watching, watching));
}


@override
int get hashCode {
    return Object.hash(runtimeType,table,const DeepCollectionEquality().hash(view),selectedPeer,const DeepCollectionEquality().hash(outputs),outputTree,const DeepCollectionEquality().hash(watching));
}

@override
String toString() {
    return 'PeersState(table: $table, view: $view, selectedPeer: $selectedPeer, outputs: $outputs, outputTree: $outputTree, watching: $watching)';
}


}

/// @nodoc
abstract mixin class _$PeersStateCopyWith<$Res> implements $PeersStateCopyWith<$Res> {
  factory _$PeersStateCopyWith(_PeersState value, $Res Function(_PeersState) _then) = __$PeersStateCopyWithImpl;
@override @useResult
$Res call({
 IMap<String, Peer> table, IList<String> view, SitePick? selectedPeer, IList<SiteOutput>? outputs, OutputTree? outputTree, IList<String>? watching
});


@override $SitePickCopyWith<$Res>? get selectedPeer;@override $OutputTreeCopyWith<$Res>? get outputTree;

}
/// @nodoc
class __$PeersStateCopyWithImpl<$Res>
    implements _$PeersStateCopyWith<$Res> {
  __$PeersStateCopyWithImpl(this._self, this._then);

  final _PeersState _self;
  final $Res Function(_PeersState) _then;

/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? table = null,Object? view = null,Object? selectedPeer = freezed,Object? outputs = freezed,Object? outputTree = freezed,Object? watching = freezed,}) {
  return _then(_PeersState(
table: null == table ? _self.table : table // ignore: cast_nullable_to_non_nullable
as IMap<String, Peer>,view: null == view ? _self.view : view // ignore: cast_nullable_to_non_nullable
as IList<String>,selectedPeer: freezed == selectedPeer ? _self.selectedPeer : selectedPeer // ignore: cast_nullable_to_non_nullable
as SitePick?,outputs: freezed == outputs ? _self.outputs : outputs // ignore: cast_nullable_to_non_nullable
as IList<SiteOutput>?,outputTree: freezed == outputTree ? _self.outputTree : outputTree // ignore: cast_nullable_to_non_nullable
as OutputTree?,watching: freezed == watching ? _self.watching : watching // ignore: cast_nullable_to_non_nullable
as IList<String>?,
  ));
}

/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SitePickCopyWith<$Res>? get selectedPeer {
    if (_self.selectedPeer == null) {
    return null;
  }

  return $SitePickCopyWith<$Res>(_self.selectedPeer!, (value) {
    return _then(_self.copyWith(selectedPeer: value));
  });
}/// Create a copy of PeersState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$OutputTreeCopyWith<$Res>? get outputTree {
    if (_self.outputTree == null) {
    return null;
  }

  return $OutputTreeCopyWith<$Res>(_self.outputTree!, (value) {
    return _then(_self.copyWith(outputTree: value));
  });
}
}

// dart format on
