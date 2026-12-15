//! Where a diagnostic sits: a file with its line and column, or a place with
//! no file already in words. Split out of `diag/mod.rs` for the line cap.

use std::path::{Path, PathBuf};

/// Where a problem sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Place {
    /// A file, with its line and column when known.
    File {
        path: PathBuf,
        line: Option<usize>,
        col: Option<usize>,
    },
    /// A place with no file, such as `pack <name>:3`, already in words.
    Words(String),
}

impl Place {
    /// `path:line[:col]` with the path written by `path_text`: as people
    /// read it ([`mindtape::display_path`]) or as a program does
    /// ([`mindtape::slash_path`]).
    pub(super) fn text(&self, path_text: fn(&Path) -> String) -> String {
        match self {
            Self::File { path, line, col } => {
                let mut text = path_text(path);
                if let Some(line) = line {
                    text.push_str(&format!(":{line}"));
                    if let Some(col) = col {
                        text.push_str(&format!(":{col}"));
                    }
                }
                text
            }
            Self::Words(words) => words.clone(),
        }
    }
}
