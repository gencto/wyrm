import 'view_project.dart';

/// Where an entry of a project's menu is: the top-level index, and the
/// index inside that group for one of its pages.
final class MenuPath {
  const MenuPath(this.at, [this.child]);

  /// `2` or `2/0`, as the state keeps it; null for what is neither.
  static MenuPath? of(String? text) {
    final parts = (text ?? '').split('/').map(int.tryParse).toList();
    return switch (parts) {
      [final int at] => MenuPath(at),
      [final int at, final int child] => MenuPath(at, child),
      _ => null,
    };
  }

  final int at;
  final int? child;

  String get text => child == null ? '$at' : '$at/$child';
}

/// The menu after an edit, and the entry picked in it.
final class MenuEdited {
  const MenuEdited(this.nav, [this.picked]);

  final List<ViewNavDef> nav;
  final MenuPath? picked;
}

/// The entry at [path]; null when there is none.
ViewNavDef? menuEntryAt(List<ViewNavDef> nav, MenuPath? path) {
  final top = path == null ? null : nav.elementAtOrNull(path.at);
  final child = path?.child;
  return child == null ? top : top?.children.elementAtOrNull(child);
}

/// A group that lists its pages one by one (not one per child of a node).
bool _lists(ViewNavDef? n) => n != null && n.label != null && n.each == null;

ViewNavDef _group(ViewNavDef g, List<ViewNavDef> children) =>
    ViewNavDef(label: g.label, children: children);

/// An item for [page] is added: into the picked group that lists its
/// pages, else at the end of the menu.
MenuEdited menuAddPage(List<ViewNavDef> nav, String page, MenuPath? picked) {
  final item = ViewNavDef(page: page);
  final group = picked == null ? null : nav.elementAtOrNull(picked.at);
  if (picked != null && _lists(group)) {
    final children = [...group!.children, item];
    return MenuEdited(
      [...nav]..[picked.at] = _group(group, children),
      MenuPath(picked.at, children.length - 1),
    );
  }
  return MenuEdited([...nav, item], MenuPath(nav.length));
}

/// A group named [label] is added at the end, empty.
MenuEdited menuAddGroup(List<ViewNavDef> nav, String label) =>
    MenuEdited([...nav, ViewNavDef(label: label)], MenuPath(nav.length));

/// The entry at [path] is removed (a group with its items).
MenuEdited? menuRemove(List<ViewNavDef> nav, MenuPath path) {
  final top = nav.elementAtOrNull(path.at);
  final child = path.child;
  if (top == null) {
    return null;
  }
  if (child == null) {
    return MenuEdited([...nav]..removeAt(path.at));
  }
  if (child >= top.children.length) {
    return null;
  }
  return MenuEdited(
    [...nav]..[path.at] = _group(top, [...top.children]..removeAt(child)),
  );
}

/// The entry at [path] moves [by] places among its neighbours.
MenuEdited? menuMove(List<ViewNavDef> nav, MenuPath path, int by) {
  final top = nav.elementAtOrNull(path.at);
  final child = path.child;
  if (top == null) {
    return null;
  }
  if (child == null) {
    final to = (path.at + by).clamp(0, nav.length - 1);
    if (to == path.at) {
      return null;
    }
    final moved = [...nav]..removeAt(path.at);
    return MenuEdited(moved..insert(to, top), MenuPath(to));
  }
  final items = top.children;
  final to = (child + by).clamp(0, items.length - 1);
  if (child >= items.length || to == child) {
    return null;
  }
  final moved = [...items]..removeAt(child);
  return MenuEdited(
    [...nav]..[path.at] = _group(top, moved..insert(to, items[child])),
    MenuPath(path.at, to),
  );
}

/// A top-level page goes into the group just before it; a page of a group
/// comes out, to just after its group.
MenuEdited? menuNest(List<ViewNavDef> nav, MenuPath path) {
  final top = nav.elementAtOrNull(path.at);
  final child = path.child;
  if (top == null) {
    return null;
  }
  if (child != null) {
    final item = top.children.elementAtOrNull(child);
    if (item == null) {
      return null;
    }
    return MenuEdited(
      [...nav]
        ..[path.at] = _group(top, [...top.children]..removeAt(child))
        ..insert(path.at + 1, item),
      MenuPath(path.at + 1),
    );
  }
  final before = path.at == 0 ? null : nav[path.at - 1];
  if (top.label != null || top.each != null || !_lists(before)) {
    return null;
  }
  final children = [...before!.children, top];
  return MenuEdited(
    [...nav]
      ..[path.at - 1] = _group(before, children)
      ..removeAt(path.at),
    MenuPath(path.at - 1, children.length - 1),
  );
}

/// One item per child of a node: a top-level page with the parameter
/// [param] (null: one item again), or a group that shows [page] once per
/// child of its [param] (null: a group that lists its pages, empty).
MenuEdited? menuEach(
  List<ViewNavDef> nav,
  MenuPath path, {
  String? page,
  String? param,
}) {
  final top = nav.elementAtOrNull(path.at);
  if (top == null || path.child != null) {
    return null;
  }
  final next = top.label == null
      ? ViewNavDef(page: top.page, each: param)
      : param == null
      ? ViewNavDef(label: top.label)
      : ViewNavDef(label: top.label, page: page, each: param);
  return MenuEdited([...nav]..[path.at] = next, path);
}
