// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'inbox_draft.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$InboxDraft {

/// Its id on this computer (`d-7`), told to the author.
 String get id; Draft get draft; DraftSource get source;/// When it came, µs since the epoch, UTC.
 int get receivedUs; DraftState get state;/// What the checks found; none is bad when it came in.
 IList<DraftFault> get faults;/// What the person said when they declined it.
 String? get said;/// Where a flow's draft was checked; null for a view's.
 DraftPlace? get place;/// What it did when it was accepted, for Undo; null for a flow, which
/// is only opened in the editor.
 DraftApplied? get applied;
/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$InboxDraftCopyWith<InboxDraft> get copyWith => _$InboxDraftCopyWithImpl<InboxDraft>(this as InboxDraft, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as InboxDraft;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is InboxDraft&&(identical(other.id, _this.id) || other.id == _this.id)&&(identical(other.draft, _this.draft) || other.draft == _this.draft)&&(identical(other.source, _this.source) || other.source == _this.source)&&(identical(other.receivedUs, _this.receivedUs) || other.receivedUs == _this.receivedUs)&&(identical(other.state, _this.state) || other.state == _this.state)&&const DeepCollectionEquality().equals(other.faults, _this.faults)&&(identical(other.said, _this.said) || other.said == _this.said)&&(identical(other.place, _this.place) || other.place == _this.place)&&(identical(other.applied, _this.applied) || other.applied == _this.applied));
}


@override
int get hashCode {
  final _this = this as InboxDraft;
  return Object.hash(runtimeType,_this.id,_this.draft,_this.source,_this.receivedUs,_this.state,const DeepCollectionEquality().hash(_this.faults),_this.said,_this.place,_this.applied);
}

@override
String toString() {
  final _this = this as InboxDraft;
  return 'InboxDraft(id: ${_this.id}, draft: ${_this.draft}, source: ${_this.source}, receivedUs: ${_this.receivedUs}, state: ${_this.state}, faults: ${_this.faults}, said: ${_this.said}, place: ${_this.place}, applied: ${_this.applied})';
}


}

/// @nodoc
abstract mixin class $InboxDraftCopyWith<$Res>  {
  factory $InboxDraftCopyWith(InboxDraft value, $Res Function(InboxDraft) _then) = _$InboxDraftCopyWithImpl;
@useResult
$Res call({
 String id, Draft draft, DraftSource source, int receivedUs, DraftState state, IList<DraftFault> faults, String? said, DraftPlace? place, DraftApplied? applied
});


$DraftCopyWith<$Res> get draft;$DraftSourceCopyWith<$Res> get source;$DraftPlaceCopyWith<$Res>? get place;$DraftAppliedCopyWith<$Res>? get applied;

}
/// @nodoc
class _$InboxDraftCopyWithImpl<$Res>
    implements $InboxDraftCopyWith<$Res> {
  _$InboxDraftCopyWithImpl(this._self, this._then);

  final InboxDraft _self;
  final $Res Function(InboxDraft) _then;

/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? id = null,Object? draft = null,Object? source = null,Object? receivedUs = null,Object? state = null,Object? faults = null,Object? said = freezed,Object? place = freezed,Object? applied = freezed,}) {
  return _then(InboxDraft(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,draft: null == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as Draft,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as DraftSource,receivedUs: null == receivedUs ? _self.receivedUs : receivedUs // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as DraftState,faults: null == faults ? _self.faults : faults // ignore: cast_nullable_to_non_nullable
as IList<DraftFault>,said: freezed == said ? _self.said : said // ignore: cast_nullable_to_non_nullable
as String?,place: freezed == place ? _self.place : place // ignore: cast_nullable_to_non_nullable
as DraftPlace?,applied: freezed == applied ? _self.applied : applied // ignore: cast_nullable_to_non_nullable
as DraftApplied?,
  ));
}
/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftCopyWith<$Res> get draft {
  
  return $DraftCopyWith<$Res>(_self.draft, (value) {
    return _then(_self.copyWith(draft: value));
  });
}/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftSourceCopyWith<$Res> get source {
  
  return $DraftSourceCopyWith<$Res>(_self.source, (value) {
    return _then(_self.copyWith(source: value));
  });
}/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftPlaceCopyWith<$Res>? get place {
    if (_self.place == null) {
    return null;
  }

  return $DraftPlaceCopyWith<$Res>(_self.place!, (value) {
    return _then(_self.copyWith(place: value));
  });
}/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftAppliedCopyWith<$Res>? get applied {
    if (_self.applied == null) {
    return null;
  }

  return $DraftAppliedCopyWith<$Res>(_self.applied!, (value) {
    return _then(_self.copyWith(applied: value));
  });
}
}



/// @nodoc


class _InboxDraft implements InboxDraft {
  const _InboxDraft({required this.id, required this.draft, required this.source, required this.receivedUs, this.state = DraftState.waiting, this.faults = const IListConst([]), this.said, this.place, this.applied});
  

/// Its id on this computer (`d-7`), told to the author.
@override final  String id;
@override final  Draft draft;
@override final  DraftSource source;
/// When it came, µs since the epoch, UTC.
@override final  int receivedUs;
@override@JsonKey() final  DraftState state;
/// What the checks found; none is bad when it came in.
@override@JsonKey() final  IList<DraftFault> faults;
/// What the person said when they declined it.
@override final  String? said;
/// Where a flow's draft was checked; null for a view's.
@override final  DraftPlace? place;
/// What it did when it was accepted, for Undo; null for a flow, which
/// is only opened in the editor.
@override final  DraftApplied? applied;

/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$InboxDraftCopyWith<_InboxDraft> get copyWith => __$InboxDraftCopyWithImpl<_InboxDraft>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _InboxDraft&&(identical(other.id, id) || other.id == id)&&(identical(other.draft, draft) || other.draft == draft)&&(identical(other.source, source) || other.source == source)&&(identical(other.receivedUs, receivedUs) || other.receivedUs == receivedUs)&&(identical(other.state, state) || other.state == state)&&const DeepCollectionEquality().equals(other.faults, faults)&&(identical(other.said, said) || other.said == said)&&(identical(other.place, place) || other.place == place)&&(identical(other.applied, applied) || other.applied == applied));
}


@override
int get hashCode {
    return Object.hash(runtimeType,id,draft,source,receivedUs,state,const DeepCollectionEquality().hash(faults),said,place,applied);
}

@override
String toString() {
    return 'InboxDraft(id: $id, draft: $draft, source: $source, receivedUs: $receivedUs, state: $state, faults: $faults, said: $said, place: $place, applied: $applied)';
}


}

/// @nodoc
abstract mixin class _$InboxDraftCopyWith<$Res> implements $InboxDraftCopyWith<$Res> {
  factory _$InboxDraftCopyWith(_InboxDraft value, $Res Function(_InboxDraft) _then) = __$InboxDraftCopyWithImpl;
@override @useResult
$Res call({
 String id, Draft draft, DraftSource source, int receivedUs, DraftState state, IList<DraftFault> faults, String? said, DraftPlace? place, DraftApplied? applied
});


@override $DraftCopyWith<$Res> get draft;@override $DraftSourceCopyWith<$Res> get source;@override $DraftPlaceCopyWith<$Res>? get place;@override $DraftAppliedCopyWith<$Res>? get applied;

}
/// @nodoc
class __$InboxDraftCopyWithImpl<$Res>
    implements _$InboxDraftCopyWith<$Res> {
  __$InboxDraftCopyWithImpl(this._self, this._then);

  final _InboxDraft _self;
  final $Res Function(_InboxDraft) _then;

/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? id = null,Object? draft = null,Object? source = null,Object? receivedUs = null,Object? state = null,Object? faults = null,Object? said = freezed,Object? place = freezed,Object? applied = freezed,}) {
  return _then(_InboxDraft(
id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as String,draft: null == draft ? _self.draft : draft // ignore: cast_nullable_to_non_nullable
as Draft,source: null == source ? _self.source : source // ignore: cast_nullable_to_non_nullable
as DraftSource,receivedUs: null == receivedUs ? _self.receivedUs : receivedUs // ignore: cast_nullable_to_non_nullable
as int,state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as DraftState,faults: null == faults ? _self.faults : faults // ignore: cast_nullable_to_non_nullable
as IList<DraftFault>,said: freezed == said ? _self.said : said // ignore: cast_nullable_to_non_nullable
as String?,place: freezed == place ? _self.place : place // ignore: cast_nullable_to_non_nullable
as DraftPlace?,applied: freezed == applied ? _self.applied : applied // ignore: cast_nullable_to_non_nullable
as DraftApplied?,
  ));
}

/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftCopyWith<$Res> get draft {
  
  return $DraftCopyWith<$Res>(_self.draft, (value) {
    return _then(_self.copyWith(draft: value));
  });
}/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftSourceCopyWith<$Res> get source {
  
  return $DraftSourceCopyWith<$Res>(_self.source, (value) {
    return _then(_self.copyWith(source: value));
  });
}/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftPlaceCopyWith<$Res>? get place {
    if (_self.place == null) {
    return null;
  }

  return $DraftPlaceCopyWith<$Res>(_self.place!, (value) {
    return _then(_self.copyWith(place: value));
  });
}/// Create a copy of InboxDraft
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftAppliedCopyWith<$Res>? get applied {
    if (_self.applied == null) {
    return null;
  }

  return $DraftAppliedCopyWith<$Res>(_self.applied!, (value) {
    return _then(_self.copyWith(applied: value));
  });
}
}

// dart format on
