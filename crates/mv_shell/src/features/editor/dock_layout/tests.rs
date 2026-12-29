//! Unit tests for dock layout reordering, stacking, floating, and clamping.

use super::*;

fn panel(id: &str) -> PanelId {
    PanelId::new(id)
}

#[test]
fn insert_panel_reorders_within_a_slot() {
    let mut slot = DockSlotState::new(
        vec![panel("project"), panel("console"), panel("tools")],
        Some(panel("project")),
    );

    slot.insert_panel(panel("console"), 0);
    assert_eq!(
        slot.panels,
        vec![panel("console"), panel("project"), panel("tools")]
    );

    slot.insert_panel(panel("project"), 2);
    assert_eq!(
        slot.panels,
        vec![panel("console"), panel("project"), panel("tools")]
    );
}

#[test]
fn move_panel_to_index_across_slots() {
    let mut layout = ShellDockLayout::default();

    layout.move_panel_to(&panel("console"), DockSlotLocation::Left, 0);
    assert_eq!(
        layout.left.panels,
        vec![panel("console"), panel("project"), panel("layers")]
    );
    assert!(layout.bottom.panels.is_empty());

    layout.move_panel_to(&panel("project"), DockSlotLocation::Right, 1);
    assert_eq!(
        layout.right.panels,
        vec![panel("inspector"), panel("project"), panel("tileset")]
    );
    assert!(layout.left.panels.contains(&panel("console")));
}

#[test]
fn moving_to_the_same_position_is_a_no_op() {
    let mut layout = ShellDockLayout::default();
    layout.left.insert_panel(panel("console"), 1);

    layout.move_panel_to(&panel("console"), DockSlotLocation::Left, 1);
    assert_eq!(
        layout.left.panels,
        vec![panel("project"), panel("console"), panel("layers")]
    );

    layout.move_panel_to(&panel("console"), DockSlotLocation::Left, 3);
    assert_eq!(
        layout.left.panels,
        vec![panel("project"), panel("layers"), panel("console")]
    );
}

#[test]
fn bottom_dock_height_is_clamped_to_available_space() {
    let mut bottom = BottomDockState::new(vec![panel("console")], Some(panel("console")));

    assert_eq!(bottom.desired_expanded_height(800.0), 180.0);

    bottom.height = 1_000.0;
    assert_eq!(
        bottom.desired_expanded_height(800.0),
        BottomDockState::max_expanded_height(800.0)
    );

    bottom.height = 10.0;
    assert_eq!(
        bottom.desired_expanded_height(800.0),
        BottomDockState::MIN_EXPANDED_HEIGHT
    );

    assert_eq!(bottom.desired_expanded_height(100.0), 55.0);
}

#[test]
fn craft_dock_split_iconic_float_and_close_roundtrip() {
    let mut layout = ShellDockLayout::default();

    // Split layers into a second stacked group in Left dock
    layout.left.split_into_new_group(&panel("layers"));
    assert_eq!(layout.left.groups.len(), 2);
    assert_eq!(layout.left.groups[0].panels, vec![panel("project")]);
    assert_eq!(layout.left.groups[1].panels, vec![panel("layers")]);

    // Merge back
    layout.left.merge_groups();
    assert_eq!(layout.left.groups.len(), 1);
    assert_eq!(layout.left.panels, vec![panel("project"), panel("layers")]);

    // Iconic rail toggle
    layout.left.toggle_iconic();
    assert!(layout.left.iconic);
    layout.left.toggle_iconic();
    assert!(!layout.left.iconic);

    // Float & re-dock
    layout.float_panel(&panel("tileset"), [120.0, 80.0]);
    assert_eq!(layout.floating.len(), 1);
    assert!(!layout.right.panels.contains(&panel("tileset")));
    layout.move_panel(&panel("tileset"), DockSlotLocation::Right);
    assert!(layout.floating.is_empty());
    assert!(layout.right.panels.contains(&panel("tileset")));

    // Close & restore
    layout.close_panel(&panel("project"));
    assert!(layout.closed_panels.contains(&panel("project")));
    assert!(!layout.left.panels.contains(&panel("project")));
    layout.restore_panel(&panel("project"), DockSlotLocation::Left);
    assert!(!layout.closed_panels.contains(&panel("project")));
    assert!(layout.left.panels.contains(&panel("project")));
}

#[test]
fn move_panel_to_top_and_bottom_groups_in_side_slot() {
    let mut layout = ShellDockLayout::default();

    // Split `layers` to the bottom of the left column.
    layout.move_panel_to_target(
        &panel("layers"),
        DockSlotLocation::Left,
        DockDropTarget::NewGroup { group_idx: 1 },
    );
    assert_eq!(layout.left.groups.len(), 2);
    assert_eq!(layout.left.groups[0].panels, vec![panel("project")]);
    assert_eq!(layout.left.groups[1].panels, vec![panel("layers")]);

    // Move `layers` to the top of the left column (swapping top and bottom).
    layout.move_panel_to_target(
        &panel("layers"),
        DockSlotLocation::Left,
        DockDropTarget::NewGroup { group_idx: 0 },
    );
    assert_eq!(layout.left.groups.len(), 2);
    assert_eq!(layout.left.groups[0].panels, vec![panel("layers")]);
    assert_eq!(layout.left.groups[1].panels, vec![panel("project")]);

    // Drop a panel from the right slot onto the bottom of the left column.
    layout.move_panel_to_target(
        &panel("tileset"),
        DockSlotLocation::Left,
        DockDropTarget::NewGroup { group_idx: 2 },
    );
    assert_eq!(layout.left.groups.len(), 3);
    assert_eq!(layout.left.groups[2].panels, vec![panel("tileset")]);
    assert!(!layout.right.panels.contains(&panel("tileset")));

    // Merge `tileset` back into group 0 as a tab.
    layout.move_panel_to_target(
        &panel("tileset"),
        DockSlotLocation::Left,
        DockDropTarget::Tab {
            group_idx: 0,
            tab_index: 1,
        },
    );
    assert_eq!(layout.left.groups.len(), 2);
    assert_eq!(
        layout.left.groups[0].panels,
        vec![panel("layers"), panel("tileset")]
    );
}

#[test]
fn dropping_single_group_onto_own_edge_is_noop() {
    let mut layout = ShellDockLayout::default();
    layout.left.insert_panel_as_new_group(panel("layers"), 1);
    assert_eq!(layout.left.groups.len(), 2);

    layout.left.insert_panel_as_new_group(panel("project"), 0);
    assert_eq!(layout.left.groups.len(), 2);
    assert_eq!(layout.left.groups[0].panels, vec![panel("project")]);
    assert_eq!(layout.left.groups[1].panels, vec![panel("layers")]);
}
