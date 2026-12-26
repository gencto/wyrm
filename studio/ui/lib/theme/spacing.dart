import 'package:flutter/widgets.dart';

/// The spacing scale — layer 3 of the theme strategy (see `common.dart`).
///
/// A 4-point scale, doubling from [sm]. A value off the scale is a smell: the
/// point is that screens built from these line up with each other.
abstract final class AppSpacing {
  /// No space, where a constructor asks for every side.
  static const double none = 0;

  static const double xs = 4;
  static const double sm = 8;
  static const double md = 16;
  static const double lg = 24;
  static const double xl = 32;

  /// Between the parts of a site in the switcher: its mark, name, route
  /// and state.
  static const double siteParts = 10;

  /// Between a site's name and the route under it.
  static const double siteLines = 2;

  // The flow editor's gaps off the scale, named for what they part
  // (studio/docs/design/specs/flow-editor.md).

  /// Between the parts of one row: a mark and its label, a block row's
  /// label and value, a field and its unit, a list editor's cells.
  static const double flowRowParts = 6;

  /// Between the lines of a stack: a label and its field, the notes under
  /// the palette, the inspector's foot, a list editor's rows.
  static const double flowLines = 6;

  /// Between chips that wrap: a scope's suggestions, a shortcut's key
  /// combinations.
  static const double flowChips = 6;

  /// Between the key glyphs of a shortcut in the canvas menu.
  static const double flowKeyGlyphs = 1;

  /// Between the key chips of one shortcut in the shortcut card.
  static const double flowKeyChips = 3;

  /// Between a command's name and its keys in the shortcut card.
  static const double flowShortcutRow = 12;

  /// Between two stages of the pipeline (the wires run there), and
  /// between two parallel steps of one stage.
  static const double flowStage = 36;
  static const double flowLane = 8;

  /// Between a named stage's title and its first step.
  static const double flowStageTitle = 8;

  /// Between two segments of the bar of a run.
  static const double flowSegment = 2;

  /// Between the two columns of the shortcut card.
  static const double flowShortcutColumns = 28;

  /// Between a palette block type's tag, name and value.
  static const double flowPaletteRow = 10;

  /// Between the sections of the custom block dialog.
  static const double flowDialogSections = 14;

  /// Between the buttons at the foot of a flow editor dialog.
  static const double flowDialogButtons = 10;

  /// Between the title, field, problem and buttons of the name dialog.
  static const double flowNameDialog = 12;

  /// Between the logo, the path and the actions of the flow editor's top
  /// bar.
  static const double flowTopBar = 18;

  /// Between the state, the buttons and the close of the top bar.
  static const double flowTopBarActions = 10;

  /// Sites' map: the room around it, above it and between its legend and
  /// its nodes.
  static const double map = 18;

  /// Between the provider's mark and the label of a company sign-in
  /// button, and between the parts of a row of the sign-in cards.
  static const double signInMark = 12;

  /// Between the company sign-in buttons, and a button and its note; also
  /// between the two buttons of a sign-in card.
  static const double signInWays = 10;

  /// Between the kinds of account in the log-in form's switch.
  static const double kinds = 2;

  /// Between the blocks of the log-in form (board `Login`: 22) and its
  /// fields (16), the lines of a sign-in card (6), the account card's
  /// lines (3) and the form's fields and hint (14).
  static const double logInBlocks = 22;

  /// Between a broker's dot, its lines and `Change`.
  static const double broker = 14;
  static const double logInFields = 14;
  static const double cardLines = 6;
  static const double accountLines = 3;
}

/// Ready-made gaps, so a layout reads as rhythm rather than arithmetic.
abstract final class Gaps {
  /// Vertical — the common case, since columns dominate these layouts.
  static const Widget xs = SizedBox(height: AppSpacing.xs);
  static const Widget sm = SizedBox(height: AppSpacing.sm);
  static const Widget md = SizedBox(height: AppSpacing.md);
  static const Widget lg = SizedBox(height: AppSpacing.lg);
  static const Widget xl = SizedBox(height: AppSpacing.xl);

  /// The step rhythm of a wizard and a workspace page (boards *Add a link*,
  /// *Studio · Links*), named for what they part.
  ///
  /// Between a line and the caption or the warning under it (a field and
  /// the key it makes, a step's number and its question).
  static const Widget caption = SizedBox(height: 6);

  /// Between a section's title and its content (On which broker, the
  /// checks).
  static const Widget sectionTitle = SizedBox(height: 10);

  /// Before a closing note under a grid of cards.
  static const Widget closingNote = SizedBox(height: 14);

  /// Between the groups of one step (the cards, the name, the rights).
  static const Widget stepGroup = SizedBox(height: 18);

  /// Between a step's question and its content.
  static const Widget stepContent = SizedBox(height: 20);

  /// Between a list's title and note and its first row (a wizard's
  /// answers).
  static const Widget listStart = SizedBox(height: 10);

  /// Between a page's header and its tabs.
  static const Widget pageTabs = SizedBox(height: 22);

  /// Between a page's tabs and what the tab on screen says of itself.
  static const Widget tabNote = SizedBox(height: 18);

  /// Horizontal, for a `Row`.
  static const Widget hXs = SizedBox(width: AppSpacing.xs);
  static const Widget hSm = SizedBox(width: AppSpacing.sm);
  static const Widget hMd = SizedBox(width: AppSpacing.md);
  static const Widget hLg = SizedBox(width: AppSpacing.lg);
  static const Widget hXl = SizedBox(width: AppSpacing.xl);

  /// Under the flow inspector's *Problems* label, above its first problem.
  static const Widget flowInspectorLabel = SizedBox(height: 6);

  /// Above a flow inspector field's editor that has an error under it.
  static const Widget flowInspectorEditorTop = SizedBox(height: 6);

  /// Between a flow inspector field's editor and its link button.
  static const Widget hFlowInspectorButtons = SizedBox(width: 6);

  /// Between a workspace page's header and the table or tabs under it
  /// (Flows, Access).
  static const Widget underHeader = SizedBox(height: 20);

  /// Between a page header and a second button under it (Sites' token).
  static const Widget underButtons = SizedBox(height: 14);

  /// Above Sites' map.
  static const Widget aboveMap = SizedBox(height: AppSpacing.map);

  /// Between the parts of the Assistant's rights panel.
  static const Widget rightsPart = SizedBox(height: 10);

  /// Between the error dialog's icon and its title.
  static const Widget hErrorIcon = SizedBox(width: 14);

  /// Between the notices and the cards of the review panel.
  static const Widget reviewCards = SizedBox(height: 12);

  /// Between the parts of a toast: its mark, its words, its close.
  static const Widget hToastParts = SizedBox(width: 12);

  /// Between the groups of the views lab's left side, and between the
  /// messages of its A2UI tab.
  static const Widget viewsLabGroup = SizedBox(height: 12);

  /// Between the lines of a view's checks.
  static const Widget viewChecks = SizedBox(height: 10);
}

/// Padding built from the same scale, and the paddings the canvas repeats,
/// named for what they pad.
abstract final class Insets {
  static const sm = EdgeInsets.all(AppSpacing.sm);
  static const md = EdgeInsets.all(AppSpacing.md);
  static const lg = EdgeInsets.all(AppSpacing.lg);

  /// Screen-edge padding: generous horizontally, tighter vertically.
  static const screen = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: AppSpacing.lg,
  );

  /// Inside a one-line control of a fixed height: a field, a chip, a
  /// search box, a block's header row.
  static const control = EdgeInsets.symmetric(horizontal: 10);

  /// Inside a card or a row of a card list (Account › Security's options
  /// and devices, a found gateway, a notice).
  static const card = EdgeInsets.symmetric(horizontal: 14, vertical: 12);

  /// Inside an alert or a banner that spans its panel.
  static const notice = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: 14,
  );

  /// Inside a bordered panel of System: a value's tile, the Log toolbar
  /// (board `System`).
  static const systemPanel = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: 14,
  );

  /// Around System's main column, beside the attention panel (board
  /// `System`: 28 at the sides).
  static const systemColumn = EdgeInsets.symmetric(
    horizontal: 28,
    vertical: AppSpacing.lg,
  );

  /// Around an Assistant card: indented past the avatar column (42) and
  /// apart from the next card.
  static const assistantCard = EdgeInsets.only(left: 42, bottom: 12);

  /// An Assistant line under the model's mark: indented past the avatar
  /// column, as [assistantCard] is.
  static const assistantIndent = EdgeInsets.only(left: 42);

  /// The title row of a card with rows under it (a plan, a run): as
  /// [card] at the sides and the top, tighter above the first row.
  static const cardHead = EdgeInsets.fromLTRB(14, 12, 14, 10);

  /// One row of a card (a plan's step, a suggestion's title): as [card]
  /// at the sides, tighter between rows.
  static const cardRow = EdgeInsets.symmetric(horizontal: 14, vertical: 10);

  /// The line that closes a card under its rows (a note): tighter under
  /// the last row, as [card] at the bottom.
  static const cardFoot = EdgeInsets.fromLTRB(14, 10, 14, 12);

  /// Inside a warning band in a card (a link's finding, a caution).
  static const band = EdgeInsets.symmetric(horizontal: 10, vertical: 6);

  /// Inside a removable chip: the text, then its close button.
  static const chip = EdgeInsets.only(left: AppSpacing.sm, right: 2);

  /// Around a wizard's steps in its left rail (board *Add a link*).
  static const wizardRail = EdgeInsets.fromLTRB(12, 20, 12, 20);

  /// Around the label above a wizard's steps.
  static const wizardRailLabel = EdgeInsets.only(
    left: AppSpacing.sm,
    bottom: 12,
  );

  /// Inside a setting's card above a table (Quarantine's admission
  /// options).
  static const settingCard = EdgeInsets.symmetric(horizontal: 14, vertical: 6);

  /// Around a wizard's answers in its right column.
  static const wizardAnswers = EdgeInsets.all(20);

  /// Around a wizard's step: its question and its content.
  static const wizardStep = EdgeInsets.fromLTRB(30, 28, 30, 30);

  /// Around a wizard's Back and Continue.
  static const wizardFoot = EdgeInsets.symmetric(horizontal: 30, vertical: 14);

  /// Inside a pill that filters a list (a category of the official list).
  static const filterPill = EdgeInsets.symmetric(horizontal: 14);

  /// Around a workspace page's header, tabs and table (board *Studio ·
  /// Links*: 28 around, 40 under the table).
  static const workspacePage = EdgeInsets.fromLTRB(28, 28, 28, 40);

  /// Inside the short tag of a card of the official list (`MB`).
  static const catalogTag = EdgeInsets.symmetric(horizontal: 5, vertical: 2);

  /// Inside a chip of a card of the official list (`built in`, the
  /// official mark).
  static const catalogChip = EdgeInsets.symmetric(horizontal: 6, vertical: 2);

  /// Inside a step of a wizard's rail.
  static const railStep = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: 12,
  );

  /// Inside a row of a package's checks.
  static const checkRow = EdgeInsets.symmetric(horizontal: 14, vertical: 10);

  /// Inside an action card of an inspector.
  static const actionCard = EdgeInsets.symmetric(horizontal: 10, vertical: 10);

  /// Around an inspector's header (its eyebrow, title, pill and key).
  static const inspectorHead = EdgeInsets.fromLTRB(20, 22, 20, AppSpacing.md);

  /// Around an inspector's facts.
  static const inspectorFacts = EdgeInsets.all(20);

  /// Around an inspector's groups of actions and its form.
  static const inspectorBody = EdgeInsets.fromLTRB(20, 18, 20, 20);

  /// Above the label of an inspector's group of actions.
  static const inspectorGroup = EdgeInsets.only(top: 6);

  /// Before the rows of a list or a map inside another one (the value
  /// rows editor of a form).
  static const nestedRows = EdgeInsets.only(left: AppSpacing.md);

  /// Inside a field of a value rows editor: a key, a text, a number.
  static const rowField = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: AppSpacing.sm,
  );

  /// Around the label of an inspector's form.
  static const inspectorForm = EdgeInsets.symmetric(vertical: 6);

  /// Inside an inspector's boxed note at the bottom.
  static const inspectorFooter = EdgeInsets.all(14);

  /// Around a small text button beside chips (`+ prefix`).
  static const textLink = EdgeInsets.symmetric(horizontal: 6, vertical: 3);

  // The flow editor (studio/docs/design/specs/flow-editor.md).

  /// Around the block palette's search box.
  static const flowPaletteSearch = EdgeInsets.all(10);

  /// Around the block palette's list of entries.
  static const flowPaletteList = EdgeInsets.fromLTRB(6, 0, 6, 12);

  /// Inside the notes under the block palette.
  static const flowPaletteNotes = EdgeInsets.fromLTRB(12, 10, 12, 14);

  /// Inside a group header of the block palette: its chevron and name.
  static const flowPaletteGroup = EdgeInsets.symmetric(horizontal: 6);

  /// Inside a point or an action row of the palette's Tree tab.
  static const flowPaletteTreeRow = EdgeInsets.fromLTRB(
    22,
    0,
    AppSpacing.sm,
    0,
  );

  /// Inside a dialog of the flow editor (a custom block, a name).
  static const flowDialog = EdgeInsets.all(22);

  /// Inside the head of the flow inspector: its kind, title and note.
  static const flowInspectorHead = EdgeInsets.fromLTRB(
    18,
    AppSpacing.md,
    18,
    12,
  );

  /// Around the name field above the flow inspector's head.
  static const flowInspectorName = EdgeInsets.fromLTRB(
    18,
    AppSpacing.md,
    18,
    0,
  );

  /// Around the flow inspector's list of fields.
  static const flowInspectorList = EdgeInsets.symmetric(
    horizontal: 18,
    vertical: 10,
  );

  /// Under a link button at the top of the flow inspector's list.
  static const flowInspectorLink = EdgeInsets.only(bottom: 6);

  /// Around the label of the flow inspector's first group of fields.
  static const flowInspectorFirstGroup = EdgeInsets.only(top: 2, bottom: 2);

  /// Around the label of a later group of fields: apart from the one above.
  static const flowInspectorGroup = EdgeInsets.only(top: 14, bottom: 2);

  /// Inside the foot of the flow inspector.
  static const flowInspectorFoot = EdgeInsets.fromLTRB(18, 14, 18, 18);

  /// The box where items of an `Each` list are added.
  static const flowEachAdd = EdgeInsets.symmetric(horizontal: 8, vertical: 7);

  /// A line under an item of an `Each` list: what is wrong with it, in
  /// line with the item's text.
  static const flowEachProblem = EdgeInsets.only(left: 28, bottom: 2);

  /// Around a problem of the flow summary in the inspector.
  static const flowInspectorProblem = EdgeInsets.symmetric(vertical: 6);

  /// Above a problem's dot, so it sits on the first line of its text.
  static const flowInspectorProblemDot = EdgeInsets.only(top: 6);

  /// Around a list editor that takes the inspector's width under its label.
  static const flowInspectorWideEditor = EdgeInsets.fromLTRB(
    0,
    0,
    6,
    AppSpacing.sm,
  );

  /// Inside an output field of the inspector: its value and its targets.
  static const flowInspectorOutput = EdgeInsets.symmetric(
    horizontal: 10,
    vertical: AppSpacing.xs,
  );

  /// Around a run button of the inspector that says why it is off.
  static const flowInspectorRunWhy = EdgeInsets.symmetric(vertical: 6);

  /// Inside an inspector text field that holds several lines.
  static const flowTextEditorLines = EdgeInsets.symmetric(
    horizontal: 10,
    vertical: 6,
  );

  /// Inside a suggest field of the inspector, before its menu button.
  static const flowSuggestField = EdgeInsets.only(left: 10);

  /// Inside the pipeline popup: around its steps, its header row and the
  /// line under the steps.
  static const flowPipeline = EdgeInsets.fromLTRB(20, 12, 20, 16);
  static const flowPipelineHead = EdgeInsets.only(left: 20, right: 8);
  static const flowPipelineFoot = EdgeInsets.symmetric(
    horizontal: 20,
    vertical: 10,
  );

  /// Inside a step's pill, and an instance row of an open repeat step.
  static const flowStepPill = EdgeInsets.symmetric(horizontal: 10);
  static const flowStepInstances = EdgeInsets.fromLTRB(10, 2, 10, 6);

  /// Inside a kind or tag chip in a flow block's header.
  static const flowBlockChip = EdgeInsets.symmetric(
    horizontal: AppSpacing.xs,
    vertical: 1,
  );

  /// Inside a row of a flow block: its label, value and link row.
  static const flowBlockRow = EdgeInsets.symmetric(horizontal: 12);

  /// Around the − / + row under a flow block's fields.
  static const flowBlockToolsMargin = EdgeInsets.fromLTRB(
    12,
    AppSpacing.xs,
    12,
    0,
  );

  /// Above the − / + buttons, under the line that opens their row.
  static const flowBlockTools = EdgeInsets.only(top: 6);

  /// Inside a command input of a flow block, drawn as a button.
  static const flowBlockCommand = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: 2,
  );

  /// Around the icon of a flow block row's action button.
  static const flowBlockRowAction = EdgeInsets.all(3);

  /// How far the flow canvas pans past its edges.
  static const flowCanvasBoundary = EdgeInsets.all(200);

  /// Inside the legend over the flow canvas.
  static const flowLegend = EdgeInsets.symmetric(
    horizontal: 12,
    vertical: AppSpacing.sm,
  );

  /// Inside the title row of the flow canvas menu.
  static const flowMenuTitle = EdgeInsets.fromLTRB(14, 6, 14, 6);

  /// Above the menu's `Fields ▸` checklist, so it opens beside its item.
  static const flowMenuFields = EdgeInsets.only(top: 40);

  /// Inside the title of the `Fields ▸` checklist.
  static const flowMenuFieldsTitle = EdgeInsets.fromLTRB(12, 6, 12, 6);

  /// Inside a field of the `Fields ▸` checklist.
  static const flowMenuField = EdgeInsets.symmetric(horizontal: 12);

  /// Inside the card of the scope prompt.
  static const flowScopePrompt = EdgeInsets.all(12);

  /// Inside a suggested scope's chip of the scope prompt.
  static const flowScopeChip = EdgeInsets.symmetric(horizontal: 6, vertical: 3);

  /// Inside a key chip of the shortcut card.
  static const flowKeyChip = EdgeInsets.symmetric(horizontal: 6);

  /// Above a command's name in the shortcut card, level with its keys.
  static const flowShortcutLabel = EdgeInsets.only(top: 3);

  /// Under a group's title in the shortcut card.
  static const flowShortcutGroupTitle = EdgeInsets.only(bottom: 6);

  /// Inside the head of the shortcut card: its title and close button.
  static const flowShortcutHead = EdgeInsets.fromLTRB(
    18,
    10,
    AppSpacing.sm,
    10,
  );

  /// Around the groups of the shortcut card.
  static const flowShortcutBody = EdgeInsets.fromLTRB(
    18,
    14,
    18,
    AppSpacing.md,
  );

  /// Inside the note at the foot of the shortcut card.
  static const flowShortcutFoot = EdgeInsets.fromLTRB(18, 10, 18, 12);

  /// Above and below the flow editor's top bar.
  static const flowTopBar = EdgeInsets.symmetric(vertical: 6);

  /// At the sides of the row bar (flow-editor.md §20), as the top bar's.
  static const flowRowBar = EdgeInsets.symmetric(horizontal: AppSpacing.md);

  /// The scrolling body of a workspace page with a header (Flows, Access,
  /// Sites): roomy at the sides and the top, more below the last row.
  static const workspace = EdgeInsets.fromLTRB(28, 28, 28, 40);

  /// Around Sites' map, inside its card.
  static const map = EdgeInsets.all(AppSpacing.map);

  /// Inside a banner across a page (Sites' connections waiting).
  static const waiting = EdgeInsets.symmetric(horizontal: 14, vertical: 10);

  // ---- the log-in page, the unlock, the lock and the step-up ----

  /// Around the log-in form, in its panel (login.md §1: 40 × 32).
  static const logInForm = EdgeInsets.symmetric(
    horizontal: AppSpacing.xl,
    vertical: 40,
  );

  /// Around the welcome while the tree opens.
  static const welcome = EdgeInsets.symmetric(vertical: 40);

  /// Around the hero's content (login.md §2: 40 × 48).
  static const hero = EdgeInsets.fromLTRB(48, 40, 48, 40);

  /// Beside the hero's logo mark.
  static const heroMark = EdgeInsets.only(right: 1);

  /// Inside a broker's row and its card.
  static const broker = EdgeInsets.symmetric(horizontal: 14, vertical: 10);

  /// Above a footer's text, under its rule (the log-in form, the unlock).
  static const footer = EdgeInsets.only(top: 14);

  /// Beside the label of a button of a fixed height (the alert's buttons,
  /// *Find on this network*, *Probe*).
  static const button = EdgeInsets.symmetric(horizontal: 14);

  /// Inside the card *Finish signing in in your browser* (board
  /// `SignInWaiting`).
  static const signInCard = EdgeInsets.all(20);

  /// Around the kinds of account in the log-in form's switch.
  static const kindTrack = EdgeInsets.all(3);

  /// Inside the message box of a request for access.
  static const messageBox = EdgeInsets.symmetric(horizontal: 12, vertical: 10);

  /// Beside the label of a quiet button of a card (`Cancel`, `Sign out`).
  static const cardButton = EdgeInsets.symmetric(horizontal: AppSpacing.md);

  /// Inside the box of the CA code on the trust card.
  static const caCode = EdgeInsets.all(12);

  /// Inside the panel of found gateways, and the step-up's device row.
  static const panelBox = EdgeInsets.all(14);

  /// Above a bullet's dot, to sit on the first line of its text.
  static const bulletDot = EdgeInsets.only(top: 7);

  /// Above *Probe a range instead*, under the reasons.
  static const probeRange = EdgeInsets.only(top: 10);

  /// Inside a tag of a found gateway.
  static const foundTag = EdgeInsets.symmetric(horizontal: 7, vertical: 1);

  /// Above and below the round unlock button and its lines.
  static const unlockButton = EdgeInsets.symmetric(vertical: 6);

  /// Inside the account card of the unlock.
  static const accountCard = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: 14,
  );

  /// The step-up dialog: its head, the box of changes, a row under them
  /// (the password, the device), the gap above its foot and the foot.
  static const dialogHead = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    22,
    AppSpacing.lg,
    6,
  );
  static const dialogList = EdgeInsets.symmetric(
    horizontal: AppSpacing.lg,
    vertical: 10,
  );
  static const dialogRow = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    6,
    AppSpacing.lg,
    AppSpacing.none,
  );
  static const dialogFootGap = EdgeInsets.only(top: 12);
  static const dialogFoot = EdgeInsets.symmetric(
    horizontal: AppSpacing.lg,
    vertical: 18,
  );

  /// Inside the level badge of a step-up change.
  static const levelBadge = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: 2,
  );

  /// Inside a small dialog: a confirmation, a reason, a panel of fields.
  static const dialog = EdgeInsets.all(22);

  /// Inside a tile of the builder's palette, and a row of its layers.
  static const viewEditorTile = EdgeInsets.symmetric(horizontal: AppSpacing.sm);
  static const viewEditorLayer = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: AppSpacing.xs,
  );

  /// A page of a group, in the builder's *Menu*: set in under its group.
  static const viewEditorNested = EdgeInsets.only(left: AppSpacing.lg);

  /// Under a field of the builder's forms.
  static const viewEditorField = EdgeInsets.only(bottom: AppSpacing.sm);

  /// Inside a side panel of the views builder.
  static const viewEditorPanel = EdgeInsets.all(AppSpacing.md);

  /// Inside a text field of a form dialog: room above and below the text,
  /// so the caret does not fill the field's height.
  static const formField = EdgeInsets.symmetric(horizontal: 12, vertical: 14);

  /// Inside a one-line box of a fixed height that holds what is typed or
  /// picked, and a pill button of the same build: the top bar's site and
  /// search boxes, Explorer's filter, the value viewer's editor, a field of
  /// *Probe a range*.
  static const field = EdgeInsets.symmetric(horizontal: 12);

  /// Inside a badge of a fixed height: a count, a level, a failure, the
  /// label of a tick of the trend.
  static const badge = EdgeInsets.symmetric(horizontal: 6);

  /// Inside a row of a menu (the account's, a node's, the flow canvas's).
  static const menuItem = EdgeInsets.symmetric(horizontal: 14);

  /// Before the route under a site's name in the list of sites: the width
  /// of the row's mark and the gap after it.
  static const siteRoute = EdgeInsets.only(left: 18);

  /// Inside a box set into a card or a sheet: a note, a tile, a section,
  /// the trend's tip.
  static const innerBox = EdgeInsets.symmetric(horizontal: 12, vertical: 10);

  /// Inside a small box with a border of its own: code or a command, a
  /// problem, a failed read, an item that asks for attention.
  static const box = EdgeInsets.all(12);

  /// Around what fills a panel or the foot of a card and has no border of
  /// its own: the items of a list, a card's buttons, the line said where
  /// a grid has no rows.
  static const listPanel = EdgeInsets.all(12);

  /// Around the words said where a panel has nothing to list.
  static const emptyNote = EdgeInsets.all(20);

  /// Around the line said in place of the rows of a table or a list.
  static const tableNote = EdgeInsets.all(14);

  /// Inside a card that pads all its sides alike: a review card, a toast,
  /// an action card, a command card, a card of the official list.
  static const cardBody = EdgeInsets.all(14);

  /// Inside a section card, and around an inspector's body.
  static const sectionCard = EdgeInsets.all(18);

  /// Inside and around the card of a panel that failed.
  static const panelFault = EdgeInsets.all(20);

  /// The rows of a table of facts (a label, then what it says): the label
  /// is parted from its value, and each row after the first from the one
  /// above it.
  static const factLabel = EdgeInsets.only(right: AppSpacing.md);
  static const factLabelNext = EdgeInsets.only(right: AppSpacing.md, top: 6);
  static const factValueNext = EdgeInsets.only(top: 6);

  /// The same in the panel that asks for attention, its labels closer.
  static const attentionLabel = EdgeInsets.only(right: 14);
  static const attentionLabelNext = EdgeInsets.only(right: 14, top: 6);

  /// Above an icon, to sit on the first line of the row text beside it (a
  /// notice, a banner, why a value is locked).
  static const iconInRow = EdgeInsets.only(top: 1);

  /// Above an icon or a check box, to sit on the first line of the body
  /// text beside it.
  static const iconInBody = EdgeInsets.only(top: 2);

  /// Above a radio mark, to sit on the first line of its choice.
  static const radioMark = EdgeInsets.only(top: 3);

  /// Above the dot of a row of a card, to sit on the first line of its
  /// text.
  static const rowDot = EdgeInsets.only(top: 5);

  /// Above the links under a message (a problem's, a toast's).
  static const messageLinks = EdgeInsets.only(top: 2);

  /// Above and below the rows of a menu (the account's, a node's, the
  /// flow canvas's).
  static const menu = EdgeInsets.symmetric(vertical: 6);

  /// The head of a menu: who is logged in.
  static const menuHead = EdgeInsets.fromLTRB(14, AppSpacing.sm, 14, 10);

  /// Inside a small tag set in a line: a count in the tree, a code, a
  /// shortcut.
  static const tag = EdgeInsets.symmetric(horizontal: 6, vertical: 2);

  /// Inside the track of a row of segments, around the segments.
  static const segmentTrack = EdgeInsets.all(3);

  /// A band of the value viewer under its value: why it is locked, its
  /// quality.
  static const viewerBand = EdgeInsets.fromLTRB(14, AppSpacing.sm, 14, 10);

  /// After the last cell of a row of the points table.
  static const pointsRow = EdgeInsets.only(right: 12);

  // --- the task sheet (a task's blocks, as a side sheet and as a dialog)

  /// The head and the foot of the task sheet, as a sheet and as a dialog.
  static const sheetHead = EdgeInsets.fromLTRB(20, 18, 20, 12);
  static const sheetHeadDialog = EdgeInsets.fromLTRB(24, 22, 24, 12);
  static const sheetFoot = EdgeInsets.fromLTRB(20, 14, 20, 18);
  static const sheetFootDialog = EdgeInsets.fromLTRB(24, 14, 24, 20);

  /// Above the dot of a card of the sheet, to sit on its title's line.
  static const sheetCardDot = EdgeInsets.only(top: 6);

  /// Inside the tag beside a section's title.
  static const sheetTag = EdgeInsets.symmetric(horizontal: 6, vertical: 1);

  /// Before a section's chips, in line with its title past its check box.
  static const sheetChips = EdgeInsets.only(left: 26);

  /// Inside a pill of the sheet that is tapped (a link, a copy).
  static const sheetPill = EdgeInsets.symmetric(horizontal: 10, vertical: 5);

  /// Inside a field of the sheet.
  static const sheetField = EdgeInsets.symmetric(horizontal: 12, vertical: 11);

  // --- the error dialog (docs/design/specs/errors.md)

  /// The head of the error dialog: its icon and its title.
  static const errorHead = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    22,
    AppSpacing.lg,
    AppSpacing.none,
  );

  /// Around the dot of a line of advice: on its first line, before it.
  static const errorAdviceDot = EdgeInsets.only(top: 9, right: 10);

  /// Above the details of an error, under their rule.
  static const errorDetails = EdgeInsets.only(top: 6);

  /// The rows of the details, in line with their title past its chevron.
  static const errorDetailRows = EdgeInsets.fromLTRB(
    22,
    AppSpacing.xs,
    AppSpacing.none,
    6,
  );

  /// The foot of the error dialog: its buttons.
  static const errorFoot = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    14,
    AppSpacing.lg,
    20,
  );

  /// Beside the label of the error dialog's main button.
  static const errorButton = EdgeInsets.symmetric(horizontal: 18);

  // --- the value viewer

  /// Inside the chip of the key the viewer shows.
  static const viewerKey = EdgeInsets.symmetric(horizontal: 7, vertical: 2);

  /// Beside the viewer's tabs (Text, Table).
  static const viewerTabs = EdgeInsets.symmetric(horizontal: 6);

  /// Around the notes above the viewer's table.
  static const viewerTableNotes = EdgeInsets.fromLTRB(
    14,
    AppSpacing.sm,
    14,
    AppSpacing.none,
  );

  /// Around the viewer's editor.
  static const viewerEditor = EdgeInsets.fromLTRB(14, 12, 14, 10);

  /// Around the value the viewer shows.
  static const viewerValue = EdgeInsets.fromLTRB(14, 12, 14, AppSpacing.md);

  /// The viewer's foot: its buttons.
  static const viewerFoot = EdgeInsets.fromLTRB(
    14,
    AppSpacing.sm,
    10,
    AppSpacing.sm,
  );

  /// Inside the box of the viewer's text editor.
  static const viewerTextBox = EdgeInsets.symmetric(
    horizontal: 10,
    vertical: AppSpacing.sm,
  );

  // --- the review panel (the staged changes)

  /// The head, the list and the foot of the review panel.
  static const reviewHead = EdgeInsets.fromLTRB(22, 20, 14, AppSpacing.md);
  static const reviewList = EdgeInsets.fromLTRB(
    22,
    AppSpacing.md,
    22,
    AppSpacing.md,
  );
  static const reviewFoot = EdgeInsets.fromLTRB(22, AppSpacing.md, 22, 20);

  /// Inside a tag that names a thing in a line of mono text: a change's
  /// operation, what an action returns.
  static const monoTag = EdgeInsets.symmetric(horizontal: 7, vertical: 3);

  // --- the Problems drawer

  /// The head of the drawer, the label above its list, and its list.
  static const problemsHead = EdgeInsets.symmetric(
    horizontal: 20,
    vertical: AppSpacing.md,
  );
  static const problemsLabel = EdgeInsets.fromLTRB(20, 12, 20, AppSpacing.xs);
  static const problemsList = EdgeInsets.symmetric(
    horizontal: 12,
    vertical: AppSpacing.sm,
  );

  /// Around the dot of a problem: on its first line, before it.
  static const problemDot = EdgeInsets.only(top: 6, right: 10);

  // --- the node tree

  /// The head of the tree (its title and its filter), its rows, a row,
  /// and the note under them with the rule above it.
  static const treeHead = EdgeInsets.fromLTRB(12, 14, 12, 10);
  static const treeRows = EdgeInsets.fromLTRB(
    AppSpacing.sm,
    AppSpacing.none,
    AppSpacing.sm,
    12,
  );
  static const treeRow = EdgeInsets.only(bottom: 1);
  static const treeNoteMargin = EdgeInsets.fromLTRB(
    12,
    AppSpacing.none,
    12,
    14,
  );
  static const treeNote = EdgeInsets.only(top: 12);

  // --- Explorer

  /// The header of the node on screen, a tab's content, and the note
  /// above the points.
  static const explorerHeader = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    20,
    AppSpacing.lg,
    AppSpacing.none,
  );
  static const explorerTab = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    18,
    AppSpacing.lg,
    AppSpacing.none,
  );
  static const explorerPointsNote = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    12,
    AppSpacing.lg,
    AppSpacing.none,
  );

  /// Inside the box that says a node has nothing to show.
  static const explorerEmpty = EdgeInsets.symmetric(
    vertical: 48,
    horizontal: 24,
  );

  // --- menus

  /// The first line of a node's menu (its key), the title of a group of
  /// its commands, and the lines under the account's rule.
  static const nodeMenuHead = EdgeInsets.fromLTRB(14, 6, 14, AppSpacing.xs);
  static const menuGroupTitle = EdgeInsets.fromLTRB(14, 10, 14, AppSpacing.xs);
  static const accountMenuLines = EdgeInsets.fromLTRB(
    14,
    12,
    14,
    AppSpacing.xs,
  );

  // --- the log

  /// Around the words said in place of the log's lines, and above and
  /// below its lines.
  static const logMessage = EdgeInsets.symmetric(
    horizontal: AppSpacing.md,
    vertical: 22,
  );
  static const logLines = EdgeInsets.symmetric(vertical: 6);

  // --- System: the standby pair, the panel that asks for attention

  /// Inside the card of the standby pair.
  static const standbyCard = EdgeInsets.all(20);

  /// The head and the facts of the panel that asks for attention.
  static const attentionHead = EdgeInsets.fromLTRB(20, 18, 20, 14);
  static const attentionFacts = EdgeInsets.fromLTRB(20, AppSpacing.md, 20, 20);

  // --- the security dialog

  /// The head and the body of the security dialog.
  static const securityHead = EdgeInsets.symmetric(
    horizontal: AppSpacing.lg,
    vertical: 20,
  );
  static const securityBody = EdgeInsets.symmetric(
    horizontal: AppSpacing.lg,
    vertical: 18,
  );

  // --- the Assistant: the conversation, a task's card, the task list

  /// Around the conversation, in the drawer and on the page.
  static const conversationDense = EdgeInsets.fromLTRB(
    14,
    14,
    14,
    AppSpacing.md,
  );
  static const conversation = EdgeInsets.fromLTRB(
    AppSpacing.lg,
    20,
    AppSpacing.lg,
    AppSpacing.lg,
  );

  /// Inside the bubble of what the user asked.
  static const askBubble = EdgeInsets.symmetric(horizontal: 14, vertical: 12);

  /// Above the answer's text, to sit on the line of the mark before it.
  static const answerText = EdgeInsets.only(top: 5);

  /// Inside the chip of a key the answer read.
  static const readChip = EdgeInsets.symmetric(
    horizontal: AppSpacing.sm,
    vertical: 3,
  );

  /// The title, the caution band and the text of a task's card (its
  /// buttons are [listPanel]).
  static const taskCardTitle = EdgeInsets.fromLTRB(14, 12, 14, AppSpacing.sm);
  static const taskCardCaution = EdgeInsets.symmetric(
    horizontal: 14,
    vertical: AppSpacing.sm,
  );
  static const taskCardText = EdgeInsets.fromLTRB(14, AppSpacing.none, 14, 12);

  /// The note under *New task*, the label of a group of tasks, and a row
  /// of the task list.
  static const taskListNote = EdgeInsets.fromLTRB(2, 10, 2, AppSpacing.sm);
  static const taskListLabel = EdgeInsets.fromLTRB(2, 10, 2, 6);
  static const taskListRow = EdgeInsets.symmetric(horizontal: 10, vertical: 9);

  /// A suggestion the Assistant offers, as a tile.
  static const suggestionTile = EdgeInsets.fromLTRB(12, 9, 12, 10);

  /// The parts of the card of what the Assistant found: its head, its
  /// rows, what is missing, the note under the rows, the timeline's head,
  /// the trend and the foot.
  static const foundHead = EdgeInsets.fromLTRB(12, 9, 12, 9);
  static const foundRows = EdgeInsets.fromLTRB(12, 10, 12, AppSpacing.xs);
  static const foundMissing = EdgeInsets.fromLTRB(12, 6, 12, AppSpacing.none);
  static const foundNote = EdgeInsets.fromLTRB(12, 2, 12, 10);
  static const foundTimelineHead = EdgeInsets.fromLTRB(12, 9, 12, 6);
  static const foundTrend = EdgeInsets.fromLTRB(
    AppSpacing.xs,
    AppSpacing.none,
    12,
    AppSpacing.sm,
  );
  static const foundFoot = EdgeInsets.fromLTRB(12, AppSpacing.sm, 12, 10);

  // --- the table grid (a table value in the viewer and in the flow editor)

  /// The bar above the grid (its filter and its tools), the message under
  /// it, and a cell at rest and being edited.
  static const gridBar = EdgeInsets.fromLTRB(
    12,
    AppSpacing.sm,
    AppSpacing.sm,
    AppSpacing.sm,
  );
  static const gridMessage = EdgeInsets.fromLTRB(
    14,
    AppSpacing.none,
    14,
    AppSpacing.sm,
  );
  static const gridCell = EdgeInsets.symmetric(horizontal: AppSpacing.sm);
  static const gridCellEditing = EdgeInsets.symmetric(horizontal: 6);

  /// The views lab's bar of width and density above the surface.
  static const viewsLabBar = EdgeInsets.fromLTRB(16, 12, 16, 12);

  /// Under the views lab's frame of a surface.
  static const viewsLabFrame = EdgeInsets.only(bottom: AppSpacing.md);

  /// Around the views lab's tabs (checks, messages, data).
  static const viewsLabTabs = EdgeInsets.all(12);

  /// Under one row of the views lab's Data tab.
  static const viewsLabDataRow = EdgeInsets.only(bottom: AppSpacing.sm);

  /// Above a check's mark, to set it on the first line of its text.
  static const viewCheckMark = EdgeInsets.only(top: 5);

  /// Inside the alarm count of a view project's menu item.
  static const viewBadge = EdgeInsets.symmetric(horizontal: 6);

  /// A view project's sidebar item, at the top level and inside a group.
  static const viewMenuItem = EdgeInsets.only(left: 10, right: AppSpacing.sm);
  static const viewMenuNested = EdgeInsets.only(left: 22, right: AppSpacing.sm);

  /// Around a view project's sidebar.
  static const viewSidebar = EdgeInsets.all(10);

  /// Above the items of a group of a view project's sidebar: its label.
  static const viewMenuGroup = EdgeInsets.fromLTRB(10, 12, 8, 4);

  /// Inside one of a view project's top tabs, and one item of its *More*
  /// sheet.
  static const viewTab = EdgeInsets.symmetric(horizontal: 20);

  /// Inside one place of a view project's bottom bar.
  static const viewBottomPlace = EdgeInsets.symmetric(horizontal: 4);

  /// Around the rotation dots of a view project on a kiosk.
  static const viewDots = EdgeInsets.symmetric(vertical: 10);
}
