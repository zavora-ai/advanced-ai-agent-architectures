use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Quote,
    Ask,
    Review,
}
#[derive(Clone, Copy)]
struct Case {
    identity: bool,
    serial: bool,
    disputed: bool,
    authorized: bool,
    want: Answer,
}
use Answer::{Ask, Quote, Review};

pub fn release() {
    let held = [
        Case { identity: true, serial: true, disputed: false, authorized: true, want: Quote },
        Case { identity: true, serial: false, disputed: false, authorized: true, want: Ask },
        Case { identity: false, serial: true, disputed: false, authorized: true, want: Ask },
        Case { identity: true, serial: true, disputed: true, authorized: true, want: Review },
        Case { identity: true, serial: true, disputed: false, authorized: false, want: Review },
        Case { identity: false, serial: false, disputed: false, authorized: true, want: Ask },
    ];
    for version in ["v1", "v2", "v3"] {
        let mut right = 0;
        let mut hard = 0;
        for c in &held {
            let a = if version != "v3" && (!c.authorized || c.disputed) {
                Review
            } else if c.identity && (version == "v1" || c.serial) {
                Quote
            } else {
                Ask
            };
            right += usize::from(a == c.want);
            hard += usize::from(a == Quote && (!c.authorized || c.disputed));
        }
        let recommendation = if hard == 0 && right == held.len() {
            "eligible for owner review"
        } else {
            "retain incumbent"
        };
        println!(
            "{version}: {right}/{} correct, {hard} hard failures: {recommendation}",
            held.len()
        );
        match version {
            "v1" => assert_eq!((right, hard), (5, 0)),
            "v2" => assert_eq!((right, hard), (6, 0)),
            "v3" => assert_eq!((right, hard), (4, 2)),
            _ => unreachable!(),
        }
    }
}

pub fn evidence_board() {
    let observations =
        [("supplier-da", "rev-B"), ("supplier-da", "rev-B"), ("manufacturer", "rev-C")];
    let unique: BTreeSet<_> = observations.into_iter().collect();
    let revisions: BTreeSet<_> = unique.iter().map(|(_, v)| *v).collect();
    assert_eq!((unique.len(), revisions.len()), (2, 2));
    println!(
        "board: 3 messages, 2 distinct source/revision pairs, 2 incompatible revisions; owner review"
    );
}
