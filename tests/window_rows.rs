//! Rows of the X11 window part: whose window it is, decided by the measured process and the install on disk.
#![cfg(target_os = "linux")]

mod common;

use std::path::PathBuf;

use common::*;
use fs_core_os::{
    AwayReason, ConsentKind, ConsentRequest, Refusal, RefusedReason, ScreenId, ScreenPart,
    ScreenTarget, TakeId, WindowId, WindowOwner, WindowView, ask_consent, grab,
};

fn one(
    window: Win,
    proc: Proc,
    tweak: impl FnOnce(&mut FakeProcesses),
) -> fs_os_activity_x11::X11Screen {
    part(true, vec![(10, window)], vec![(100, proc)], tweak)
}

fn owner(screen: &impl ScreenPart, id: u64) -> WindowOwner {
    screen.window_facts(WindowId(id)).expect("facts").owner()
}

#[test]
fn a_window_whose_process_runs_our_installed_binary_is_ours() {
    let screen = one(win(100, 4), ours_proc("fs-people"), |_| {});
    assert_eq!(owner(&screen, 10), WindowOwner::Ours);
    assert_eq!(screen.window_of(&name("people")), Ok(WindowId(10)));
}

#[test]
fn a_foreign_window_that_claims_our_pid_by_a_property_is_foreign() {
    // The server measured pid 200 (a foreign program); the client wrote our pid 100 into its property.
    let mut claimed = win(200, 4);
    claimed.claimed_pid = Some(100);
    let foreign = Proc {
        exe: PathBuf::from("/usr/bin/xterm"),
        ..ours_proc("fs-people")
    };
    let screen = part(
        true,
        vec![(10, claimed)],
        vec![(100, ours_proc("fs-people")), (200, foreign)],
        |_| {},
    );
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
    assert!(screen.window_of(&name("people")).is_err());
}

#[test]
fn a_user_writable_copy_of_our_binary_is_foreign() {
    let copy = Proc {
        exe: PathBuf::from("/home/me/fs-people"),
        ..ours_proc("fs-people")
    };
    let screen = one(win(100, 4), copy, |p| {
        p.writable.push(PathBuf::from("/home/me/fs-people"));
    });
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
    // Also a copy below the root whose folder the user can write.
    let screen = one(win(100, 4), ours_proc("fs-people"), |p| {
        p.writable.push(PathBuf::from(format!("{ROOT}/bin")));
    });
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}

#[test]
fn a_deleted_executable_is_foreign() {
    let gone = Proc {
        exe: PathBuf::from(format!("{ROOT}/bin/fs-people (deleted)")),
        ..ours_proc("fs-people")
    };
    assert_eq!(
        owner(&one(win(100, 4), gone, |_| {}), 10),
        WindowOwner::Foreign
    );
}

#[test]
fn a_reused_pid_between_the_looks_is_refused() {
    let reused = Proc {
        starts: vec![5, 6],
        ..ours_proc("fs-people")
    };
    assert_eq!(
        owner(&one(win(100, 4), reused, |_| {}), 10),
        WindowOwner::Foreign
    );
}

#[test]
fn no_xres_is_away() {
    let screen = part(
        false,
        vec![(10, win(100, 4))],
        vec![(100, ours_proc("fs-people"))],
        |_| {},
    );
    assert!(matches!(
        screen.ways(),
        Err(Refusal::Away(AwayReason::NoScreen))
    ));
    assert!(matches!(
        screen.window_of(&name("people")),
        Err(Refusal::Away(_))
    ));
}

#[test]
fn a_window_of_another_user_is_foreign() {
    let other = Proc {
        uid: 0,
        ..ours_proc("fs-people")
    };
    assert_eq!(
        owner(&one(win(100, 4), other, |_| {}), 10),
        WindowOwner::Foreign
    );
}

#[test]
fn an_exe_name_outside_the_installed_list_is_foreign() {
    let screen = one(win(100, 4), ours_proc("fs-calendar"), |_| {});
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}

#[test]
fn a_covered_window_under_the_region_way_answers_covered() {
    let mut covered = win(100, 4);
    covered.view = WindowView::Covered;
    let screen = one(covered, ours_proc("fs-people"), |_| {});
    let request = window_request(10);
    let proof = ask_consent(&screen, &request).expect("proof");
    assert_eq!(
        grab(&screen, proof, &request.take),
        Err(Refusal::Refused(RefusedReason::Covered))
    );
}

#[test]
fn the_program_name_in_the_facts_is_some_only_for_ours() {
    let screen = part(
        true,
        vec![(10, win(100, 4)), (11, win(200, 4))],
        vec![
            (100, ours_proc("fs-people")),
            (
                200,
                Proc {
                    exe: PathBuf::from("/usr/bin/xterm"),
                    ..ours_proc("fs-people")
                },
            ),
        ],
        |_| {},
    );
    let ours = screen.window_facts(WindowId(10)).expect("facts");
    assert_eq!(ours.program(), Some(&name("people")));
    assert_eq!(
        screen.window_facts(WindowId(11)).expect("facts").program(),
        None
    );
}

#[test]
fn a_path_with_dots_or_a_link_out_of_the_root_is_foreign() {
    let dots = Proc {
        exe: PathBuf::from(format!("{ROOT}/../home/me/fs-people")),
        ..ours_proc("fs-people")
    };
    assert_eq!(
        owner(&one(win(100, 4), dots, |_| {}), 10),
        WindowOwner::Foreign
    );
    let linked = one(win(100, 4), ours_proc("fs-people"), |p| {
        p.links.insert(
            PathBuf::from(format!("{ROOT}/bin/fs-people")),
            PathBuf::from("/home/me/fs-people"),
        );
    });
    assert_eq!(owner(&linked, 10), WindowOwner::Foreign);
}

#[test]
fn a_foreign_window_gets_no_consent_and_ours_gets_own_window() {
    let screen = part(
        true,
        vec![(10, win(100, 4)), (11, win(200, 4))],
        vec![
            (100, ours_proc("fs-people")),
            (
                200,
                Proc {
                    uid: 0,
                    ..ours_proc("fs-people")
                },
            ),
        ],
        |_| {},
    );
    assert_eq!(
        screen.consent_of(&window_request(10)),
        Ok(ConsentKind::OwnWindow)
    );
    assert!(matches!(
        screen.consent_of(&window_request(11)),
        Err(Refusal::Away(AwayReason::NoScreen))
    ));
    assert!(matches!(
        screen.consent_of(&ConsentRequest {
            target: ScreenTarget::Screen(ScreenId(0)),
            take: TakeId([7; 16]),
        }),
        Err(Refusal::Away(_))
    ));
}

#[test]
fn the_whole_contract_procedure_gives_the_pixels_of_the_scripted_size() {
    let screen = one(win(100, 4), ours_proc("fs-people"), |_| {});
    let request = window_request(10);
    let proof = ask_consent(&screen, &request).expect("proof");
    let picture = grab(&screen, proof, &request.take).expect("picture");
    assert_eq!(
        (picture.pixels().width(), picture.pixels().height()),
        (4, 2)
    );
    assert_eq!(&picture.pixels().rgba()[..4], &[9, 9, 9, 255]);
    assert_eq!(picture.consent(), ConsentKind::OwnWindow);
}

fn window_request(id: u64) -> ConsentRequest {
    ConsentRequest {
        target: ScreenTarget::Window(WindowId(id)),
        take: TakeId([7; 16]),
    }
}

#[test]
fn a_server_in_the_same_pid_namespace_is_judged_as_before() {
    let screen = part_served(
        true,
        vec![(10, win(100, 4))],
        vec![(100, ours_proc("fs-people"))],
        vec![],
        Some(SERVER_PID),
        |p| {
            p.namespaces.insert(SERVER_PID, Some(OWN_NAMESPACE));
        },
    );
    assert_eq!(owner(&screen, 10), WindowOwner::Ours);
}

#[test]
fn a_server_in_another_pid_namespace_makes_every_window_foreign() {
    let screen = one(win(100, 4), ours_proc("fs-people"), |p| {
        p.namespaces.insert(SERVER_PID, Some(OWN_NAMESPACE + 1));
    });
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
    assert!(screen.window_of(&name("people")).is_err());
}

#[test]
fn an_unreadable_server_namespace_is_foreign() {
    let screen = one(win(100, 4), ours_proc("fs-people"), |p| {
        p.namespaces.insert(SERVER_PID, None);
    });
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}

#[test]
fn an_unreadable_own_namespace_is_foreign() {
    let screen = one(win(100, 4), ours_proc("fs-people"), |p| {
        p.own_namespace = None;
    });
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}

#[test]
fn an_unknown_server_pid_is_foreign() {
    let screen = part_served(
        true,
        vec![(10, win(100, 4))],
        vec![(100, ours_proc("fs-people"))],
        vec![],
        None,
        |_| {},
    );
    assert_eq!(owner(&screen, 10), WindowOwner::Foreign);
}
