use super::Problem;
use crate::suggest::Unknown;

fn with_hint(text: &str) -> Problem {
    Problem::new(text).with(Unknown {
        nearest: Some("backend".to_owned()),
        names: vec!["backend".to_owned()],
    })
}

/// The user reads the message alone. The suggestion travels as data, and the
/// CLI words it as `hint:` lines.
#[test]
fn displays_the_message_without_the_suggestion() {
    assert_eq!(
        with_hint("tags: unknown tag").to_string(),
        "tags: unknown tag"
    );
}

#[test]
fn compares_to_text_by_message_alone() {
    let problem = with_hint("tags: unknown tag");
    assert!(problem == *"tags: unknown tag");
    assert!(problem == "tags: unknown tag");
    assert!(problem != "tags: other");
}

/// A joined problem keeps each part's own unknown name and next step. The CLI
/// prints every hint under the problem it belongs to
/// (`truth/tasks/2026-11/keep-every-joined-problems-hint.typ`).
#[test]
fn join_keeps_every_parts_hint() {
    let joined = Problem::join(vec![
        with_hint("tags: unknown tag").hint("use a tag the config declares"),
        Problem::new("views.bad.filter: `x-points.nope` is not a field of `x-points`")
            .hint("`x-points` is declared `type = number`"),
    ]);

    assert_eq!(
        joined.text,
        "tags: unknown tag\nviews.bad.filter: `x-points.nope` is not a field of `x-points`"
    );
    let parts = joined.into_parts();
    let [first, second] = parts.as_slice() else {
        panic!("expected two parts, got {}", parts.len());
    };
    assert_eq!(first.hint.as_deref(), Some("use a tag the config declares"));
    assert_eq!(
        first
            .unknown
            .as_ref()
            .and_then(|unknown| unknown.nearest.as_deref()),
        Some("backend")
    );
    assert_eq!(
        second.hint.as_deref(),
        Some("`x-points` is declared `type = number`")
    );
    assert_eq!(second.unknown, None);
}

/// A problem that is one problem stands for itself.
#[test]
fn into_parts_of_one_problem_is_itself() {
    let parts = with_hint("tags: unknown tag").into_parts();
    let [only] = parts.as_slice() else {
        panic!("expected one part, got {}", parts.len());
    };
    assert_eq!(only.text, "tags: unknown tag");
}
