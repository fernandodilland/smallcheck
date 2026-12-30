//! Who can do what in a small application, with every combination of roles, action and owner.
//! `cargo run --example permissions`
use smallcheck::{Check, Gen};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Reader,
    Editor,
    Admin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Read,
    Write,
    Delete,
}

fn allowed(roles: &[&Role], action: Action, owner: bool, suspended: bool) -> bool {
    if roles.contains(&&Role::Admin) {
        return true;
    }
    !suspended
        && match action {
            Action::Read => owner || !roles.is_empty(),
            Action::Write => owner || roles.contains(&&Role::Editor),
            Action::Delete => owner,
        }
}

fn main() {
    let result = Check::new().run(|g: &mut Gen| {
        let roles = g.subset(&[Role::Reader, Role::Editor, Role::Admin]);
        let action = *g.pick(&[Action::Read, Action::Write, Action::Delete]);
        let (owner, suspended): (bool, bool) = g.any();
        let allowed = allowed(&roles, action, owner, suspended);
        assert!(!(suspended && allowed), "suspended, and it was allowed");
    });
    match result {
        Ok(report) => println!("{report}"),
        Err(error) => println!("{error}"),
    }
}
