//! Rows of the trust limits: trusted windows, the open executable object, the folders above the root, the cover and the topmost window.
#![cfg(target_os = "linux")]

mod common;

use std::path::PathBuf;

use common::*;
use fs_core_os::{
    ConsentRequest, Refusal, RefusedReason, ScreenPart, ScreenTarget, TakeId, WindowId,
    WindowOwner, WindowView, ask_consent, grab,
};
use fs_os_activity_x11::{Geometry, Layer, covered};

fn owner(screen: &impl ScreenPart, id: u64) -> WindowOwner {
    screen.window_facts(WindowId(id)).expect("facts").owner()
}

#[test]
fn a_trusted_window_of_ours_is_foreign_and_never_found() {
    let screen = part_with(
        true,
        vec![(10, win(100, 4)), (20, win(101, 4))],
        vec![(100, ours_proc("fs-people")), (101, ours_proc("fs-people"))],
        vec![20],
        |_| {},
    );
    assert_eq!(owner(&screen, 20), WindowOwner::Foreign);
    assert_eq!(screen.window_of(&name("people")), Ok(WindowId(10)));
    let request = ConsentRequest {
        target: ScreenTarget::Window(WindowId(20)),
        take: TakeId([7; 16]),
    };
    assert!(ask_consent(&screen, &request).is_err());
}

#[test]
fn an_executable_object_other_than_the_named_file_is_foreign() {
    // The link text names our file, the open object is another one (user namespace, mount).
    let swapped = Proc {
        identity: (2, 77),
        ..ours_proc("fs-people")
    };
    let screen = part(true, vec![(10, win(100, 4))], vec![(100, swapped)], |_| {});
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}

#[test]
fn a_user_writable_parent_of_the_root_is_foreign() {
    for parent in ["/opt", "/"] {
        let screen = part(
            true,
            vec![(10, win(100, 4))],
            vec![(100, ours_proc("fs-people"))],
            |p| p.writable.push(PathBuf::from(parent)),
        );
        assert_eq!(owner(&screen, 10), WindowOwner::Foreign, "{parent}");
    }
}

#[test]
fn an_override_redirect_cover_above_our_window_covers_it_and_the_grab_is_refused() {
    // The stack of the server, bottom to top: our window, then a menu-like window no window manager list names.
    let rect = |x| Geometry {
        x,
        y: 0,
        width: 4,
        height: 2,
    };
    let stack = [
        Layer {
            geometry: rect(0),
            counts: true,
        },
        Layer {
            geometry: rect(2),
            counts: true,
        },
    ];
    assert!(covered(&stack, 0));
    let mut ours = win(100, 4);
    ours.view = if covered(&stack, 0) {
        WindowView::Covered
    } else {
        WindowView::Clear
    };
    let screen = part(
        true,
        vec![(10, ours)],
        vec![(100, ours_proc("fs-people"))],
        |_| {},
    );
    let request = ConsentRequest {
        target: ScreenTarget::Window(WindowId(10)),
        take: TakeId([7; 16]),
    };
    let proof = ask_consent(&screen, &request).expect("proof");
    assert_eq!(
        grab(&screen, proof, &request.take),
        Err(Refusal::Refused(RefusedReason::Covered))
    );
}

#[test]
fn the_topmost_window_of_the_program_wins_not_the_highest_id() {
    // Stacking order bottom to top: 30 and 10 are both ours (people), 20 is tasks. 10 is above 30, though its id is lower.
    let screen = part(
        true,
        vec![(30, win(100, 4)), (10, win(101, 4)), (20, win(102, 4))],
        vec![
            (100, ours_proc("fs-people")),
            (101, ours_proc("fs-people")),
            (102, ours_proc("fs-tasks")),
        ],
        |_| {},
    );
    assert_eq!(screen.window_of(&name("people")), Ok(WindowId(10)));
    assert_eq!(screen.window_of(&name("tasks")), Ok(WindowId(20)));
    assert_eq!(
        screen.window_of(&name("calendar")),
        Err(Refusal::Refused(RefusedReason::Gone))
    );
}

#[test]
fn a_window_id_that_changes_hands_between_the_looks_is_foreign() {
    let mut moving = win(100, 4);
    moving.later_pid = Some(200);
    let screen = part(
        true,
        vec![(10, moving)],
        vec![(100, ours_proc("fs-people")), (200, ours_proc("fs-people"))],
        |_| {},
    );
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}

#[test]
fn a_process_dir_owned_by_root_is_foreign() {
    // A non-dumpable process has /proc/<pid> owned by root: its uid is not the asker's.
    let hidden = Proc {
        uid: 0,
        ..ours_proc("fs-people")
    };
    let screen = part(true, vec![(10, win(100, 4))], vec![(100, hidden)], |_| {});
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}
