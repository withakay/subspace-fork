use std::ops::Range;
use std::sync::Arc;

use gpui_kit::Context;
use gpui_kit::component::ActiveTheme as _;
use subspace_dashboard::{Tokens, code};

use super::SearchView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Plain,
    InlineCode,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LineKind {
    Plain,
    Added,
    Removed,
}

pub(super) struct Line {
    pub(super) text: String,
    pub(super) kind: LineKind,
    inline: Vec<Range<usize>>,
    pub(super) syntax: code::Runs,
}

pub(super) struct Prepared {
    pub(super) kind: Kind,
    pub(super) lines: Vec<Line>,
    pub(super) language: Option<&'static str>,
}

impl SearchView {
    /// Parsing and theme resolution run only for a new response or palette.
    pub(super) fn prepare_excerpts(&mut self, cx: &Context<Self>) {
        let theme = cx.theme().highlight_theme.clone();
        let background = Tokens::current(cx).hair;
        if self
            .excerpt_theme
            .as_ref()
            .is_some_and(|(previous, colour)| {
                Arc::ptr_eq(previous, &theme) && *colour == background
            })
        {
            return;
        }
        self.excerpts = self
            .response
            .iter()
            .flat_map(|response| &response.hits)
            .map(|hit| {
                let mut prepared = prepare(&hit.excerpt, &hit.document.metadata);
                apply_syntax(&mut prepared, &*theme, background);
                prepared
            })
            .collect();
        self.excerpt_theme = Some((theme, background));
    }
}

fn inline_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = None;
    for (index, character) in text.char_indices() {
        if character == '`' {
            if let Some(begin) = start.take() {
                if begin + 1 < index {
                    ranges.push(begin..index + 1);
                }
            } else {
                start = Some(index);
            }
        }
    }
    if start.is_some() { Vec::new() } else { ranges }
}

pub(super) fn prepare(text: &str, metadata: &str) -> Prepared {
    let diff = text.lines().any(|line| {
        line.starts_with(['+', '-'])
            && line[1..]
                .chars()
                .any(|character| matches!(character, '(' | ')' | '=' | '{' | '}'))
    });
    let lines: Vec<_> = text
        .split('\n')
        .map(|text| {
            let kind = if diff && text.starts_with('+') {
                LineKind::Added
            } else if diff && text.starts_with('-') {
                LineKind::Removed
            } else {
                LineKind::Plain
            };
            Line {
                text: text.to_owned(),
                kind,
                inline: inline_ranges(text),
                syntax: Vec::new(),
            }
        })
        .collect();
    let kind = if diff {
        Kind::Diff
    } else if lines.iter().any(|line| !line.inline.is_empty()) {
        Kind::InlineCode
    } else {
        Kind::Plain
    };
    let metadata = metadata.trim();
    let language = (!metadata.chars().any(char::is_whitespace))
        .then(|| code::language(metadata))
        .flatten();
    Prepared {
        kind,
        lines,
        language,
    }
}

pub(super) fn apply_syntax(
    prepared: &mut Prepared,
    theme: &dyn gpui_kit::base::input::HighlightStyleResolver,
    background: gpui_kit::Hsla,
) {
    let runs = prepared
        .language
        .map(|language| {
            let texts: Vec<_> = prepared
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect();
            code::line_runs(language, &texts, theme)
        })
        .unwrap_or_else(|| (0..prepared.lines.len()).map(|_| Vec::new()).collect());
    for (line, syntax) in prepared.lines.iter_mut().zip(runs) {
        if line.kind != LineKind::Plain {
            line.inline.clear();
            line.syntax.clear();
            continue;
        }
        let syntax = normalise(&line.text, syntax);
        line.syntax = if syntax.is_empty() {
            normalise(
                &line.text,
                line.inline
                    .drain(..)
                    .map(|range| {
                        (
                            range,
                            gpui_kit::HighlightStyle {
                                background_color: Some(background),
                                ..Default::default()
                            },
                        )
                    })
                    .collect(),
            )
        } else {
            line.inline.clear();
            syntax
        };
    }
}

fn normalise(text: &str, mut runs: code::Runs) -> code::Runs {
    runs.sort_by_key(|(range, _)| (range.start, range.end));
    let mut end = 0;
    runs.into_iter()
        .filter_map(|(range, style)| {
            let mut start = range.start.min(text.len()).max(end);
            let mut stop = range.end.min(text.len());
            while start < text.len() && !text.is_char_boundary(start) {
                start += 1;
            }
            while stop > 0 && !text.is_char_boundary(stop) {
                stop -= 1;
            }
            if start >= stop {
                return None;
            }
            end = stop;
            Some((start..stop, style))
        })
        .collect()
}

#[cfg(test)]
mod tests;
