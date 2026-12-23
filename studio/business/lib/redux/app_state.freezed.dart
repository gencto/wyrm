// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'app_state.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$AppState {

 ConnectivityState get connectivity; LoginState get login; SessionState get session; ThemeState get theme; LanguageState get language; SiteState get site; NodesState get nodes; LiveState get live; LinksState get links; QuarantineState get quarantine; PackagesState get packages; LinkInstallState get linkInstall; PeersState get peers; FlowsState get flows; FlowEditorState get flowEditor; TasksState get tasks; AssistantState get assistant; ChangesState get changes; HistorianState get historian; AccessState get access; SystemState get system; PanelsState get panels; WindowState get window; ProblemsState get problems; ViewsState get views; UpdatesState get updates; BackupsState get backups; BrokerUpdateState get brokerUpdate; DeviceState get device; DiscoveryState get discovery; ClockState get clock; ViewEditorState get viewEditor; SsoAttemptState get ssoAttempt; SignInAdminState get signInAdmin; DraftsState get drafts; StudioMcpState get studioMcp;
/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$AppStateCopyWith<AppState> get copyWith => _$AppStateCopyWithImpl<AppState>(this as AppState, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as AppState;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is AppState&&(identical(other.connectivity, _this.connectivity) || other.connectivity == _this.connectivity)&&(identical(other.login, _this.login) || other.login == _this.login)&&(identical(other.session, _this.session) || other.session == _this.session)&&(identical(other.theme, _this.theme) || other.theme == _this.theme)&&(identical(other.language, _this.language) || other.language == _this.language)&&(identical(other.site, _this.site) || other.site == _this.site)&&(identical(other.nodes, _this.nodes) || other.nodes == _this.nodes)&&(identical(other.live, _this.live) || other.live == _this.live)&&(identical(other.links, _this.links) || other.links == _this.links)&&(identical(other.quarantine, _this.quarantine) || other.quarantine == _this.quarantine)&&(identical(other.packages, _this.packages) || other.packages == _this.packages)&&(identical(other.linkInstall, _this.linkInstall) || other.linkInstall == _this.linkInstall)&&(identical(other.peers, _this.peers) || other.peers == _this.peers)&&(identical(other.flows, _this.flows) || other.flows == _this.flows)&&(identical(other.flowEditor, _this.flowEditor) || other.flowEditor == _this.flowEditor)&&(identical(other.tasks, _this.tasks) || other.tasks == _this.tasks)&&(identical(other.assistant, _this.assistant) || other.assistant == _this.assistant)&&(identical(other.changes, _this.changes) || other.changes == _this.changes)&&(identical(other.historian, _this.historian) || other.historian == _this.historian)&&(identical(other.access, _this.access) || other.access == _this.access)&&(identical(other.system, _this.system) || other.system == _this.system)&&(identical(other.panels, _this.panels) || other.panels == _this.panels)&&(identical(other.window, _this.window) || other.window == _this.window)&&(identical(other.problems, _this.problems) || other.problems == _this.problems)&&(identical(other.views, _this.views) || other.views == _this.views)&&(identical(other.updates, _this.updates) || other.updates == _this.updates)&&(identical(other.backups, _this.backups) || other.backups == _this.backups)&&(identical(other.brokerUpdate, _this.brokerUpdate) || other.brokerUpdate == _this.brokerUpdate)&&(identical(other.device, _this.device) || other.device == _this.device)&&(identical(other.discovery, _this.discovery) || other.discovery == _this.discovery)&&(identical(other.clock, _this.clock) || other.clock == _this.clock)&&(identical(other.viewEditor, _this.viewEditor) || other.viewEditor == _this.viewEditor)&&(identical(other.ssoAttempt, _this.ssoAttempt) || other.ssoAttempt == _this.ssoAttempt)&&(identical(other.signInAdmin, _this.signInAdmin) || other.signInAdmin == _this.signInAdmin)&&(identical(other.drafts, _this.drafts) || other.drafts == _this.drafts)&&(identical(other.studioMcp, _this.studioMcp) || other.studioMcp == _this.studioMcp));
}


@override
int get hashCode {
  final _this = this as AppState;
  return Object.hashAll([runtimeType,_this.connectivity,_this.login,_this.session,_this.theme,_this.language,_this.site,_this.nodes,_this.live,_this.links,_this.quarantine,_this.packages,_this.linkInstall,_this.peers,_this.flows,_this.flowEditor,_this.tasks,_this.assistant,_this.changes,_this.historian,_this.access,_this.system,_this.panels,_this.window,_this.problems,_this.views,_this.updates,_this.backups,_this.brokerUpdate,_this.device,_this.discovery,_this.clock,_this.viewEditor,_this.ssoAttempt,_this.signInAdmin,_this.drafts,_this.studioMcp]);
}

@override
String toString() {
  final _this = this as AppState;
  return 'AppState(connectivity: ${_this.connectivity}, login: ${_this.login}, session: ${_this.session}, theme: ${_this.theme}, language: ${_this.language}, site: ${_this.site}, nodes: ${_this.nodes}, live: ${_this.live}, links: ${_this.links}, quarantine: ${_this.quarantine}, packages: ${_this.packages}, linkInstall: ${_this.linkInstall}, peers: ${_this.peers}, flows: ${_this.flows}, flowEditor: ${_this.flowEditor}, tasks: ${_this.tasks}, assistant: ${_this.assistant}, changes: ${_this.changes}, historian: ${_this.historian}, access: ${_this.access}, system: ${_this.system}, panels: ${_this.panels}, window: ${_this.window}, problems: ${_this.problems}, views: ${_this.views}, updates: ${_this.updates}, backups: ${_this.backups}, brokerUpdate: ${_this.brokerUpdate}, device: ${_this.device}, discovery: ${_this.discovery}, clock: ${_this.clock}, viewEditor: ${_this.viewEditor}, ssoAttempt: ${_this.ssoAttempt}, signInAdmin: ${_this.signInAdmin}, drafts: ${_this.drafts}, studioMcp: ${_this.studioMcp})';
}


}

/// @nodoc
abstract mixin class $AppStateCopyWith<$Res>  {
  factory $AppStateCopyWith(AppState value, $Res Function(AppState) _then) = _$AppStateCopyWithImpl;
@useResult
$Res call({
 ConnectivityState connectivity, LoginState login, SessionState session, ThemeState theme, LanguageState language, SiteState site, NodesState nodes, LiveState live, LinksState links, QuarantineState quarantine, PackagesState packages, LinkInstallState linkInstall, PeersState peers, FlowsState flows, FlowEditorState flowEditor, TasksState tasks, AssistantState assistant, ChangesState changes, HistorianState historian, AccessState access, SystemState system, PanelsState panels, WindowState window, ProblemsState problems, ViewsState views, UpdatesState updates, BackupsState backups, BrokerUpdateState brokerUpdate, DeviceState device, DiscoveryState discovery, ClockState clock, ViewEditorState viewEditor, SsoAttemptState ssoAttempt, SignInAdminState signInAdmin, DraftsState drafts, StudioMcpState studioMcp
});


$ConnectivityStateCopyWith<$Res> get connectivity;$LoginStateCopyWith<$Res> get login;$SessionStateCopyWith<$Res> get session;$ThemeStateCopyWith<$Res> get theme;$LanguageStateCopyWith<$Res> get language;$SiteStateCopyWith<$Res> get site;$NodesStateCopyWith<$Res> get nodes;$LiveStateCopyWith<$Res> get live;$LinksStateCopyWith<$Res> get links;$QuarantineStateCopyWith<$Res> get quarantine;$PackagesStateCopyWith<$Res> get packages;$LinkInstallStateCopyWith<$Res> get linkInstall;$PeersStateCopyWith<$Res> get peers;$FlowsStateCopyWith<$Res> get flows;$FlowEditorStateCopyWith<$Res> get flowEditor;$TasksStateCopyWith<$Res> get tasks;$AssistantStateCopyWith<$Res> get assistant;$ChangesStateCopyWith<$Res> get changes;$HistorianStateCopyWith<$Res> get historian;$AccessStateCopyWith<$Res> get access;$SystemStateCopyWith<$Res> get system;$PanelsStateCopyWith<$Res> get panels;$WindowStateCopyWith<$Res> get window;$ProblemsStateCopyWith<$Res> get problems;$ViewsStateCopyWith<$Res> get views;$UpdatesStateCopyWith<$Res> get updates;$BackupsStateCopyWith<$Res> get backups;$BrokerUpdateStateCopyWith<$Res> get brokerUpdate;$DeviceStateCopyWith<$Res> get device;$DiscoveryStateCopyWith<$Res> get discovery;$ClockStateCopyWith<$Res> get clock;$ViewEditorStateCopyWith<$Res> get viewEditor;$SsoAttemptStateCopyWith<$Res> get ssoAttempt;$SignInAdminStateCopyWith<$Res> get signInAdmin;$DraftsStateCopyWith<$Res> get drafts;$StudioMcpStateCopyWith<$Res> get studioMcp;

}
/// @nodoc
class _$AppStateCopyWithImpl<$Res>
    implements $AppStateCopyWith<$Res> {
  _$AppStateCopyWithImpl(this._self, this._then);

  final AppState _self;
  final $Res Function(AppState) _then;

/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? connectivity = null,Object? login = null,Object? session = null,Object? theme = null,Object? language = null,Object? site = null,Object? nodes = null,Object? live = null,Object? links = null,Object? quarantine = null,Object? packages = null,Object? linkInstall = null,Object? peers = null,Object? flows = null,Object? flowEditor = null,Object? tasks = null,Object? assistant = null,Object? changes = null,Object? historian = null,Object? access = null,Object? system = null,Object? panels = null,Object? window = null,Object? problems = null,Object? views = null,Object? updates = null,Object? backups = null,Object? brokerUpdate = null,Object? device = null,Object? discovery = null,Object? clock = null,Object? viewEditor = null,Object? ssoAttempt = null,Object? signInAdmin = null,Object? drafts = null,Object? studioMcp = null,}) {
  return _then(AppState(
connectivity: null == connectivity ? _self.connectivity : connectivity // ignore: cast_nullable_to_non_nullable
as ConnectivityState,login: null == login ? _self.login : login // ignore: cast_nullable_to_non_nullable
as LoginState,session: null == session ? _self.session : session // ignore: cast_nullable_to_non_nullable
as SessionState,theme: null == theme ? _self.theme : theme // ignore: cast_nullable_to_non_nullable
as ThemeState,language: null == language ? _self.language : language // ignore: cast_nullable_to_non_nullable
as LanguageState,site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as SiteState,nodes: null == nodes ? _self.nodes : nodes // ignore: cast_nullable_to_non_nullable
as NodesState,live: null == live ? _self.live : live // ignore: cast_nullable_to_non_nullable
as LiveState,links: null == links ? _self.links : links // ignore: cast_nullable_to_non_nullable
as LinksState,quarantine: null == quarantine ? _self.quarantine : quarantine // ignore: cast_nullable_to_non_nullable
as QuarantineState,packages: null == packages ? _self.packages : packages // ignore: cast_nullable_to_non_nullable
as PackagesState,linkInstall: null == linkInstall ? _self.linkInstall : linkInstall // ignore: cast_nullable_to_non_nullable
as LinkInstallState,peers: null == peers ? _self.peers : peers // ignore: cast_nullable_to_non_nullable
as PeersState,flows: null == flows ? _self.flows : flows // ignore: cast_nullable_to_non_nullable
as FlowsState,flowEditor: null == flowEditor ? _self.flowEditor : flowEditor // ignore: cast_nullable_to_non_nullable
as FlowEditorState,tasks: null == tasks ? _self.tasks : tasks // ignore: cast_nullable_to_non_nullable
as TasksState,assistant: null == assistant ? _self.assistant : assistant // ignore: cast_nullable_to_non_nullable
as AssistantState,changes: null == changes ? _self.changes : changes // ignore: cast_nullable_to_non_nullable
as ChangesState,historian: null == historian ? _self.historian : historian // ignore: cast_nullable_to_non_nullable
as HistorianState,access: null == access ? _self.access : access // ignore: cast_nullable_to_non_nullable
as AccessState,system: null == system ? _self.system : system // ignore: cast_nullable_to_non_nullable
as SystemState,panels: null == panels ? _self.panels : panels // ignore: cast_nullable_to_non_nullable
as PanelsState,window: null == window ? _self.window : window // ignore: cast_nullable_to_non_nullable
as WindowState,problems: null == problems ? _self.problems : problems // ignore: cast_nullable_to_non_nullable
as ProblemsState,views: null == views ? _self.views : views // ignore: cast_nullable_to_non_nullable
as ViewsState,updates: null == updates ? _self.updates : updates // ignore: cast_nullable_to_non_nullable
as UpdatesState,backups: null == backups ? _self.backups : backups // ignore: cast_nullable_to_non_nullable
as BackupsState,brokerUpdate: null == brokerUpdate ? _self.brokerUpdate : brokerUpdate // ignore: cast_nullable_to_non_nullable
as BrokerUpdateState,device: null == device ? _self.device : device // ignore: cast_nullable_to_non_nullable
as DeviceState,discovery: null == discovery ? _self.discovery : discovery // ignore: cast_nullable_to_non_nullable
as DiscoveryState,clock: null == clock ? _self.clock : clock // ignore: cast_nullable_to_non_nullable
as ClockState,viewEditor: null == viewEditor ? _self.viewEditor : viewEditor // ignore: cast_nullable_to_non_nullable
as ViewEditorState,ssoAttempt: null == ssoAttempt ? _self.ssoAttempt : ssoAttempt // ignore: cast_nullable_to_non_nullable
as SsoAttemptState,signInAdmin: null == signInAdmin ? _self.signInAdmin : signInAdmin // ignore: cast_nullable_to_non_nullable
as SignInAdminState,drafts: null == drafts ? _self.drafts : drafts // ignore: cast_nullable_to_non_nullable
as DraftsState,studioMcp: null == studioMcp ? _self.studioMcp : studioMcp // ignore: cast_nullable_to_non_nullable
as StudioMcpState,
  ));
}
/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ConnectivityStateCopyWith<$Res> get connectivity {
  
  return $ConnectivityStateCopyWith<$Res>(_self.connectivity, (value) {
    return _then(_self.copyWith(connectivity: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LoginStateCopyWith<$Res> get login {
  
  return $LoginStateCopyWith<$Res>(_self.login, (value) {
    return _then(_self.copyWith(login: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SessionStateCopyWith<$Res> get session {
  
  return $SessionStateCopyWith<$Res>(_self.session, (value) {
    return _then(_self.copyWith(session: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ThemeStateCopyWith<$Res> get theme {
  
  return $ThemeStateCopyWith<$Res>(_self.theme, (value) {
    return _then(_self.copyWith(theme: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LanguageStateCopyWith<$Res> get language {
  
  return $LanguageStateCopyWith<$Res>(_self.language, (value) {
    return _then(_self.copyWith(language: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SiteStateCopyWith<$Res> get site {
  
  return $SiteStateCopyWith<$Res>(_self.site, (value) {
    return _then(_self.copyWith(site: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$NodesStateCopyWith<$Res> get nodes {
  
  return $NodesStateCopyWith<$Res>(_self.nodes, (value) {
    return _then(_self.copyWith(nodes: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LiveStateCopyWith<$Res> get live {
  
  return $LiveStateCopyWith<$Res>(_self.live, (value) {
    return _then(_self.copyWith(live: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LinksStateCopyWith<$Res> get links {
  
  return $LinksStateCopyWith<$Res>(_self.links, (value) {
    return _then(_self.copyWith(links: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$QuarantineStateCopyWith<$Res> get quarantine {
  
  return $QuarantineStateCopyWith<$Res>(_self.quarantine, (value) {
    return _then(_self.copyWith(quarantine: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PackagesStateCopyWith<$Res> get packages {
  
  return $PackagesStateCopyWith<$Res>(_self.packages, (value) {
    return _then(_self.copyWith(packages: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LinkInstallStateCopyWith<$Res> get linkInstall {
  
  return $LinkInstallStateCopyWith<$Res>(_self.linkInstall, (value) {
    return _then(_self.copyWith(linkInstall: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PeersStateCopyWith<$Res> get peers {
  
  return $PeersStateCopyWith<$Res>(_self.peers, (value) {
    return _then(_self.copyWith(peers: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowsStateCopyWith<$Res> get flows {
  
  return $FlowsStateCopyWith<$Res>(_self.flows, (value) {
    return _then(_self.copyWith(flows: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowEditorStateCopyWith<$Res> get flowEditor {
  
  return $FlowEditorStateCopyWith<$Res>(_self.flowEditor, (value) {
    return _then(_self.copyWith(flowEditor: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$TasksStateCopyWith<$Res> get tasks {
  
  return $TasksStateCopyWith<$Res>(_self.tasks, (value) {
    return _then(_self.copyWith(tasks: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AssistantStateCopyWith<$Res> get assistant {
  
  return $AssistantStateCopyWith<$Res>(_self.assistant, (value) {
    return _then(_self.copyWith(assistant: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ChangesStateCopyWith<$Res> get changes {
  
  return $ChangesStateCopyWith<$Res>(_self.changes, (value) {
    return _then(_self.copyWith(changes: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$HistorianStateCopyWith<$Res> get historian {
  
  return $HistorianStateCopyWith<$Res>(_self.historian, (value) {
    return _then(_self.copyWith(historian: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AccessStateCopyWith<$Res> get access {
  
  return $AccessStateCopyWith<$Res>(_self.access, (value) {
    return _then(_self.copyWith(access: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SystemStateCopyWith<$Res> get system {
  
  return $SystemStateCopyWith<$Res>(_self.system, (value) {
    return _then(_self.copyWith(system: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PanelsStateCopyWith<$Res> get panels {
  
  return $PanelsStateCopyWith<$Res>(_self.panels, (value) {
    return _then(_self.copyWith(panels: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$WindowStateCopyWith<$Res> get window {
  
  return $WindowStateCopyWith<$Res>(_self.window, (value) {
    return _then(_self.copyWith(window: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ProblemsStateCopyWith<$Res> get problems {
  
  return $ProblemsStateCopyWith<$Res>(_self.problems, (value) {
    return _then(_self.copyWith(problems: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewsStateCopyWith<$Res> get views {
  
  return $ViewsStateCopyWith<$Res>(_self.views, (value) {
    return _then(_self.copyWith(views: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$UpdatesStateCopyWith<$Res> get updates {
  
  return $UpdatesStateCopyWith<$Res>(_self.updates, (value) {
    return _then(_self.copyWith(updates: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$BackupsStateCopyWith<$Res> get backups {
  
  return $BackupsStateCopyWith<$Res>(_self.backups, (value) {
    return _then(_self.copyWith(backups: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$BrokerUpdateStateCopyWith<$Res> get brokerUpdate {
  
  return $BrokerUpdateStateCopyWith<$Res>(_self.brokerUpdate, (value) {
    return _then(_self.copyWith(brokerUpdate: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DeviceStateCopyWith<$Res> get device {
  
  return $DeviceStateCopyWith<$Res>(_self.device, (value) {
    return _then(_self.copyWith(device: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DiscoveryStateCopyWith<$Res> get discovery {
  
  return $DiscoveryStateCopyWith<$Res>(_self.discovery, (value) {
    return _then(_self.copyWith(discovery: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ClockStateCopyWith<$Res> get clock {
  
  return $ClockStateCopyWith<$Res>(_self.clock, (value) {
    return _then(_self.copyWith(clock: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewEditorStateCopyWith<$Res> get viewEditor {
  
  return $ViewEditorStateCopyWith<$Res>(_self.viewEditor, (value) {
    return _then(_self.copyWith(viewEditor: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SsoAttemptStateCopyWith<$Res> get ssoAttempt {
  
  return $SsoAttemptStateCopyWith<$Res>(_self.ssoAttempt, (value) {
    return _then(_self.copyWith(ssoAttempt: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SignInAdminStateCopyWith<$Res> get signInAdmin {
  
  return $SignInAdminStateCopyWith<$Res>(_self.signInAdmin, (value) {
    return _then(_self.copyWith(signInAdmin: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftsStateCopyWith<$Res> get drafts {
  
  return $DraftsStateCopyWith<$Res>(_self.drafts, (value) {
    return _then(_self.copyWith(drafts: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$StudioMcpStateCopyWith<$Res> get studioMcp {
  
  return $StudioMcpStateCopyWith<$Res>(_self.studioMcp, (value) {
    return _then(_self.copyWith(studioMcp: value));
  });
}
}



/// @nodoc


class _AppState implements AppState {
  const _AppState({required this.connectivity, required this.login, required this.session, required this.theme, required this.language, required this.site, required this.nodes, required this.live, required this.links, required this.quarantine, required this.packages, required this.linkInstall, required this.peers, required this.flows, required this.flowEditor, required this.tasks, required this.assistant, required this.changes, required this.historian, required this.access, required this.system, required this.panels, required this.window, required this.problems, required this.views, required this.updates, required this.backups, required this.brokerUpdate, required this.device, required this.discovery, required this.clock, required this.viewEditor, required this.ssoAttempt, required this.signInAdmin, required this.drafts, required this.studioMcp});
  

@override final  ConnectivityState connectivity;
@override final  LoginState login;
@override final  SessionState session;
@override final  ThemeState theme;
@override final  LanguageState language;
@override final  SiteState site;
@override final  NodesState nodes;
@override final  LiveState live;
@override final  LinksState links;
@override final  QuarantineState quarantine;
@override final  PackagesState packages;
@override final  LinkInstallState linkInstall;
@override final  PeersState peers;
@override final  FlowsState flows;
@override final  FlowEditorState flowEditor;
@override final  TasksState tasks;
@override final  AssistantState assistant;
@override final  ChangesState changes;
@override final  HistorianState historian;
@override final  AccessState access;
@override final  SystemState system;
@override final  PanelsState panels;
@override final  WindowState window;
@override final  ProblemsState problems;
@override final  ViewsState views;
@override final  UpdatesState updates;
@override final  BackupsState backups;
@override final  BrokerUpdateState brokerUpdate;
@override final  DeviceState device;
@override final  DiscoveryState discovery;
@override final  ClockState clock;
@override final  ViewEditorState viewEditor;
@override final  SsoAttemptState ssoAttempt;
@override final  SignInAdminState signInAdmin;
@override final  DraftsState drafts;
@override final  StudioMcpState studioMcp;

/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$AppStateCopyWith<_AppState> get copyWith => __$AppStateCopyWithImpl<_AppState>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _AppState&&(identical(other.connectivity, connectivity) || other.connectivity == connectivity)&&(identical(other.login, login) || other.login == login)&&(identical(other.session, session) || other.session == session)&&(identical(other.theme, theme) || other.theme == theme)&&(identical(other.language, language) || other.language == language)&&(identical(other.site, site) || other.site == site)&&(identical(other.nodes, nodes) || other.nodes == nodes)&&(identical(other.live, live) || other.live == live)&&(identical(other.links, links) || other.links == links)&&(identical(other.quarantine, quarantine) || other.quarantine == quarantine)&&(identical(other.packages, packages) || other.packages == packages)&&(identical(other.linkInstall, linkInstall) || other.linkInstall == linkInstall)&&(identical(other.peers, peers) || other.peers == peers)&&(identical(other.flows, flows) || other.flows == flows)&&(identical(other.flowEditor, flowEditor) || other.flowEditor == flowEditor)&&(identical(other.tasks, tasks) || other.tasks == tasks)&&(identical(other.assistant, assistant) || other.assistant == assistant)&&(identical(other.changes, changes) || other.changes == changes)&&(identical(other.historian, historian) || other.historian == historian)&&(identical(other.access, access) || other.access == access)&&(identical(other.system, system) || other.system == system)&&(identical(other.panels, panels) || other.panels == panels)&&(identical(other.window, window) || other.window == window)&&(identical(other.problems, problems) || other.problems == problems)&&(identical(other.views, views) || other.views == views)&&(identical(other.updates, updates) || other.updates == updates)&&(identical(other.backups, backups) || other.backups == backups)&&(identical(other.brokerUpdate, brokerUpdate) || other.brokerUpdate == brokerUpdate)&&(identical(other.device, device) || other.device == device)&&(identical(other.discovery, discovery) || other.discovery == discovery)&&(identical(other.clock, clock) || other.clock == clock)&&(identical(other.viewEditor, viewEditor) || other.viewEditor == viewEditor)&&(identical(other.ssoAttempt, ssoAttempt) || other.ssoAttempt == ssoAttempt)&&(identical(other.signInAdmin, signInAdmin) || other.signInAdmin == signInAdmin)&&(identical(other.drafts, drafts) || other.drafts == drafts)&&(identical(other.studioMcp, studioMcp) || other.studioMcp == studioMcp));
}


@override
int get hashCode {
    return Object.hashAll([runtimeType,connectivity,login,session,theme,language,site,nodes,live,links,quarantine,packages,linkInstall,peers,flows,flowEditor,tasks,assistant,changes,historian,access,system,panels,window,problems,views,updates,backups,brokerUpdate,device,discovery,clock,viewEditor,ssoAttempt,signInAdmin,drafts,studioMcp]);
}

@override
String toString() {
    return 'AppState(connectivity: $connectivity, login: $login, session: $session, theme: $theme, language: $language, site: $site, nodes: $nodes, live: $live, links: $links, quarantine: $quarantine, packages: $packages, linkInstall: $linkInstall, peers: $peers, flows: $flows, flowEditor: $flowEditor, tasks: $tasks, assistant: $assistant, changes: $changes, historian: $historian, access: $access, system: $system, panels: $panels, window: $window, problems: $problems, views: $views, updates: $updates, backups: $backups, brokerUpdate: $brokerUpdate, device: $device, discovery: $discovery, clock: $clock, viewEditor: $viewEditor, ssoAttempt: $ssoAttempt, signInAdmin: $signInAdmin, drafts: $drafts, studioMcp: $studioMcp)';
}


}

/// @nodoc
abstract mixin class _$AppStateCopyWith<$Res> implements $AppStateCopyWith<$Res> {
  factory _$AppStateCopyWith(_AppState value, $Res Function(_AppState) _then) = __$AppStateCopyWithImpl;
@override @useResult
$Res call({
 ConnectivityState connectivity, LoginState login, SessionState session, ThemeState theme, LanguageState language, SiteState site, NodesState nodes, LiveState live, LinksState links, QuarantineState quarantine, PackagesState packages, LinkInstallState linkInstall, PeersState peers, FlowsState flows, FlowEditorState flowEditor, TasksState tasks, AssistantState assistant, ChangesState changes, HistorianState historian, AccessState access, SystemState system, PanelsState panels, WindowState window, ProblemsState problems, ViewsState views, UpdatesState updates, BackupsState backups, BrokerUpdateState brokerUpdate, DeviceState device, DiscoveryState discovery, ClockState clock, ViewEditorState viewEditor, SsoAttemptState ssoAttempt, SignInAdminState signInAdmin, DraftsState drafts, StudioMcpState studioMcp
});


@override $ConnectivityStateCopyWith<$Res> get connectivity;@override $LoginStateCopyWith<$Res> get login;@override $SessionStateCopyWith<$Res> get session;@override $ThemeStateCopyWith<$Res> get theme;@override $LanguageStateCopyWith<$Res> get language;@override $SiteStateCopyWith<$Res> get site;@override $NodesStateCopyWith<$Res> get nodes;@override $LiveStateCopyWith<$Res> get live;@override $LinksStateCopyWith<$Res> get links;@override $QuarantineStateCopyWith<$Res> get quarantine;@override $PackagesStateCopyWith<$Res> get packages;@override $LinkInstallStateCopyWith<$Res> get linkInstall;@override $PeersStateCopyWith<$Res> get peers;@override $FlowsStateCopyWith<$Res> get flows;@override $FlowEditorStateCopyWith<$Res> get flowEditor;@override $TasksStateCopyWith<$Res> get tasks;@override $AssistantStateCopyWith<$Res> get assistant;@override $ChangesStateCopyWith<$Res> get changes;@override $HistorianStateCopyWith<$Res> get historian;@override $AccessStateCopyWith<$Res> get access;@override $SystemStateCopyWith<$Res> get system;@override $PanelsStateCopyWith<$Res> get panels;@override $WindowStateCopyWith<$Res> get window;@override $ProblemsStateCopyWith<$Res> get problems;@override $ViewsStateCopyWith<$Res> get views;@override $UpdatesStateCopyWith<$Res> get updates;@override $BackupsStateCopyWith<$Res> get backups;@override $BrokerUpdateStateCopyWith<$Res> get brokerUpdate;@override $DeviceStateCopyWith<$Res> get device;@override $DiscoveryStateCopyWith<$Res> get discovery;@override $ClockStateCopyWith<$Res> get clock;@override $ViewEditorStateCopyWith<$Res> get viewEditor;@override $SsoAttemptStateCopyWith<$Res> get ssoAttempt;@override $SignInAdminStateCopyWith<$Res> get signInAdmin;@override $DraftsStateCopyWith<$Res> get drafts;@override $StudioMcpStateCopyWith<$Res> get studioMcp;

}
/// @nodoc
class __$AppStateCopyWithImpl<$Res>
    implements _$AppStateCopyWith<$Res> {
  __$AppStateCopyWithImpl(this._self, this._then);

  final _AppState _self;
  final $Res Function(_AppState) _then;

/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? connectivity = null,Object? login = null,Object? session = null,Object? theme = null,Object? language = null,Object? site = null,Object? nodes = null,Object? live = null,Object? links = null,Object? quarantine = null,Object? packages = null,Object? linkInstall = null,Object? peers = null,Object? flows = null,Object? flowEditor = null,Object? tasks = null,Object? assistant = null,Object? changes = null,Object? historian = null,Object? access = null,Object? system = null,Object? panels = null,Object? window = null,Object? problems = null,Object? views = null,Object? updates = null,Object? backups = null,Object? brokerUpdate = null,Object? device = null,Object? discovery = null,Object? clock = null,Object? viewEditor = null,Object? ssoAttempt = null,Object? signInAdmin = null,Object? drafts = null,Object? studioMcp = null,}) {
  return _then(_AppState(
connectivity: null == connectivity ? _self.connectivity : connectivity // ignore: cast_nullable_to_non_nullable
as ConnectivityState,login: null == login ? _self.login : login // ignore: cast_nullable_to_non_nullable
as LoginState,session: null == session ? _self.session : session // ignore: cast_nullable_to_non_nullable
as SessionState,theme: null == theme ? _self.theme : theme // ignore: cast_nullable_to_non_nullable
as ThemeState,language: null == language ? _self.language : language // ignore: cast_nullable_to_non_nullable
as LanguageState,site: null == site ? _self.site : site // ignore: cast_nullable_to_non_nullable
as SiteState,nodes: null == nodes ? _self.nodes : nodes // ignore: cast_nullable_to_non_nullable
as NodesState,live: null == live ? _self.live : live // ignore: cast_nullable_to_non_nullable
as LiveState,links: null == links ? _self.links : links // ignore: cast_nullable_to_non_nullable
as LinksState,quarantine: null == quarantine ? _self.quarantine : quarantine // ignore: cast_nullable_to_non_nullable
as QuarantineState,packages: null == packages ? _self.packages : packages // ignore: cast_nullable_to_non_nullable
as PackagesState,linkInstall: null == linkInstall ? _self.linkInstall : linkInstall // ignore: cast_nullable_to_non_nullable
as LinkInstallState,peers: null == peers ? _self.peers : peers // ignore: cast_nullable_to_non_nullable
as PeersState,flows: null == flows ? _self.flows : flows // ignore: cast_nullable_to_non_nullable
as FlowsState,flowEditor: null == flowEditor ? _self.flowEditor : flowEditor // ignore: cast_nullable_to_non_nullable
as FlowEditorState,tasks: null == tasks ? _self.tasks : tasks // ignore: cast_nullable_to_non_nullable
as TasksState,assistant: null == assistant ? _self.assistant : assistant // ignore: cast_nullable_to_non_nullable
as AssistantState,changes: null == changes ? _self.changes : changes // ignore: cast_nullable_to_non_nullable
as ChangesState,historian: null == historian ? _self.historian : historian // ignore: cast_nullable_to_non_nullable
as HistorianState,access: null == access ? _self.access : access // ignore: cast_nullable_to_non_nullable
as AccessState,system: null == system ? _self.system : system // ignore: cast_nullable_to_non_nullable
as SystemState,panels: null == panels ? _self.panels : panels // ignore: cast_nullable_to_non_nullable
as PanelsState,window: null == window ? _self.window : window // ignore: cast_nullable_to_non_nullable
as WindowState,problems: null == problems ? _self.problems : problems // ignore: cast_nullable_to_non_nullable
as ProblemsState,views: null == views ? _self.views : views // ignore: cast_nullable_to_non_nullable
as ViewsState,updates: null == updates ? _self.updates : updates // ignore: cast_nullable_to_non_nullable
as UpdatesState,backups: null == backups ? _self.backups : backups // ignore: cast_nullable_to_non_nullable
as BackupsState,brokerUpdate: null == brokerUpdate ? _self.brokerUpdate : brokerUpdate // ignore: cast_nullable_to_non_nullable
as BrokerUpdateState,device: null == device ? _self.device : device // ignore: cast_nullable_to_non_nullable
as DeviceState,discovery: null == discovery ? _self.discovery : discovery // ignore: cast_nullable_to_non_nullable
as DiscoveryState,clock: null == clock ? _self.clock : clock // ignore: cast_nullable_to_non_nullable
as ClockState,viewEditor: null == viewEditor ? _self.viewEditor : viewEditor // ignore: cast_nullable_to_non_nullable
as ViewEditorState,ssoAttempt: null == ssoAttempt ? _self.ssoAttempt : ssoAttempt // ignore: cast_nullable_to_non_nullable
as SsoAttemptState,signInAdmin: null == signInAdmin ? _self.signInAdmin : signInAdmin // ignore: cast_nullable_to_non_nullable
as SignInAdminState,drafts: null == drafts ? _self.drafts : drafts // ignore: cast_nullable_to_non_nullable
as DraftsState,studioMcp: null == studioMcp ? _self.studioMcp : studioMcp // ignore: cast_nullable_to_non_nullable
as StudioMcpState,
  ));
}

/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ConnectivityStateCopyWith<$Res> get connectivity {
  
  return $ConnectivityStateCopyWith<$Res>(_self.connectivity, (value) {
    return _then(_self.copyWith(connectivity: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LoginStateCopyWith<$Res> get login {
  
  return $LoginStateCopyWith<$Res>(_self.login, (value) {
    return _then(_self.copyWith(login: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SessionStateCopyWith<$Res> get session {
  
  return $SessionStateCopyWith<$Res>(_self.session, (value) {
    return _then(_self.copyWith(session: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ThemeStateCopyWith<$Res> get theme {
  
  return $ThemeStateCopyWith<$Res>(_self.theme, (value) {
    return _then(_self.copyWith(theme: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LanguageStateCopyWith<$Res> get language {
  
  return $LanguageStateCopyWith<$Res>(_self.language, (value) {
    return _then(_self.copyWith(language: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SiteStateCopyWith<$Res> get site {
  
  return $SiteStateCopyWith<$Res>(_self.site, (value) {
    return _then(_self.copyWith(site: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$NodesStateCopyWith<$Res> get nodes {
  
  return $NodesStateCopyWith<$Res>(_self.nodes, (value) {
    return _then(_self.copyWith(nodes: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LiveStateCopyWith<$Res> get live {
  
  return $LiveStateCopyWith<$Res>(_self.live, (value) {
    return _then(_self.copyWith(live: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LinksStateCopyWith<$Res> get links {
  
  return $LinksStateCopyWith<$Res>(_self.links, (value) {
    return _then(_self.copyWith(links: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$QuarantineStateCopyWith<$Res> get quarantine {
  
  return $QuarantineStateCopyWith<$Res>(_self.quarantine, (value) {
    return _then(_self.copyWith(quarantine: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PackagesStateCopyWith<$Res> get packages {
  
  return $PackagesStateCopyWith<$Res>(_self.packages, (value) {
    return _then(_self.copyWith(packages: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$LinkInstallStateCopyWith<$Res> get linkInstall {
  
  return $LinkInstallStateCopyWith<$Res>(_self.linkInstall, (value) {
    return _then(_self.copyWith(linkInstall: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PeersStateCopyWith<$Res> get peers {
  
  return $PeersStateCopyWith<$Res>(_self.peers, (value) {
    return _then(_self.copyWith(peers: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowsStateCopyWith<$Res> get flows {
  
  return $FlowsStateCopyWith<$Res>(_self.flows, (value) {
    return _then(_self.copyWith(flows: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$FlowEditorStateCopyWith<$Res> get flowEditor {
  
  return $FlowEditorStateCopyWith<$Res>(_self.flowEditor, (value) {
    return _then(_self.copyWith(flowEditor: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$TasksStateCopyWith<$Res> get tasks {
  
  return $TasksStateCopyWith<$Res>(_self.tasks, (value) {
    return _then(_self.copyWith(tasks: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AssistantStateCopyWith<$Res> get assistant {
  
  return $AssistantStateCopyWith<$Res>(_self.assistant, (value) {
    return _then(_self.copyWith(assistant: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ChangesStateCopyWith<$Res> get changes {
  
  return $ChangesStateCopyWith<$Res>(_self.changes, (value) {
    return _then(_self.copyWith(changes: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$HistorianStateCopyWith<$Res> get historian {
  
  return $HistorianStateCopyWith<$Res>(_self.historian, (value) {
    return _then(_self.copyWith(historian: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$AccessStateCopyWith<$Res> get access {
  
  return $AccessStateCopyWith<$Res>(_self.access, (value) {
    return _then(_self.copyWith(access: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SystemStateCopyWith<$Res> get system {
  
  return $SystemStateCopyWith<$Res>(_self.system, (value) {
    return _then(_self.copyWith(system: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$PanelsStateCopyWith<$Res> get panels {
  
  return $PanelsStateCopyWith<$Res>(_self.panels, (value) {
    return _then(_self.copyWith(panels: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$WindowStateCopyWith<$Res> get window {
  
  return $WindowStateCopyWith<$Res>(_self.window, (value) {
    return _then(_self.copyWith(window: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ProblemsStateCopyWith<$Res> get problems {
  
  return $ProblemsStateCopyWith<$Res>(_self.problems, (value) {
    return _then(_self.copyWith(problems: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewsStateCopyWith<$Res> get views {
  
  return $ViewsStateCopyWith<$Res>(_self.views, (value) {
    return _then(_self.copyWith(views: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$UpdatesStateCopyWith<$Res> get updates {
  
  return $UpdatesStateCopyWith<$Res>(_self.updates, (value) {
    return _then(_self.copyWith(updates: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$BackupsStateCopyWith<$Res> get backups {
  
  return $BackupsStateCopyWith<$Res>(_self.backups, (value) {
    return _then(_self.copyWith(backups: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$BrokerUpdateStateCopyWith<$Res> get brokerUpdate {
  
  return $BrokerUpdateStateCopyWith<$Res>(_self.brokerUpdate, (value) {
    return _then(_self.copyWith(brokerUpdate: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DeviceStateCopyWith<$Res> get device {
  
  return $DeviceStateCopyWith<$Res>(_self.device, (value) {
    return _then(_self.copyWith(device: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DiscoveryStateCopyWith<$Res> get discovery {
  
  return $DiscoveryStateCopyWith<$Res>(_self.discovery, (value) {
    return _then(_self.copyWith(discovery: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ClockStateCopyWith<$Res> get clock {
  
  return $ClockStateCopyWith<$Res>(_self.clock, (value) {
    return _then(_self.copyWith(clock: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$ViewEditorStateCopyWith<$Res> get viewEditor {
  
  return $ViewEditorStateCopyWith<$Res>(_self.viewEditor, (value) {
    return _then(_self.copyWith(viewEditor: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SsoAttemptStateCopyWith<$Res> get ssoAttempt {
  
  return $SsoAttemptStateCopyWith<$Res>(_self.ssoAttempt, (value) {
    return _then(_self.copyWith(ssoAttempt: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$SignInAdminStateCopyWith<$Res> get signInAdmin {
  
  return $SignInAdminStateCopyWith<$Res>(_self.signInAdmin, (value) {
    return _then(_self.copyWith(signInAdmin: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$DraftsStateCopyWith<$Res> get drafts {
  
  return $DraftsStateCopyWith<$Res>(_self.drafts, (value) {
    return _then(_self.copyWith(drafts: value));
  });
}/// Create a copy of AppState
/// with the given fields replaced by the non-null parameter values.
@override
@pragma('vm:prefer-inline')
$StudioMcpStateCopyWith<$Res> get studioMcp {
  
  return $StudioMcpStateCopyWith<$Res>(_self.studioMcp, (value) {
    return _then(_self.copyWith(studioMcp: value));
  });
}
}

// dart format on
