// Line breaking for Frame::flow, pure (it measures through closures) so it is tested
// without a DC. As CSS white-space: normal, mostly: lines break at spaces, at gaps and
// around boxes (fields, checks, swatches); a space at a break is dropped, and so is one at
// a line's start; text pieces with no space between stay together across spans ("2h05m"
// then "."); a word wider than the whole line is cut between characters (overflow-wrap:
// anywhere), so a long email never runs out of its card.

use super::*;
use std::mem;

// A placed piece: span `span`'s bytes from..to (a box: none), `x` from the line's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Piece {
    pub(super) span: usize,
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) x: i32,
    pub(super) w: i32,
}

// A piece of a word, before it is placed: its text and font, or None for a box.
#[derive(Clone, Copy)]
struct Frag<'a> {
    span: usize,
    from: usize,
    to: usize,
    w: i32,
    src: Option<(&'a str, Font)>,
}

struct Breaker<'a, M> {
    width: i32,
    tw: M,
    lines: Vec<Vec<Piece>>,
    line: Vec<Piece>,
    x: i32,
    // Space waiting for the next word on this line (dropped if the line breaks there).
    pend: i32,
    word: Vec<Frag<'a>>,
    word_w: i32,
    spaces: Vec<(Font, i32)>,
}

// Lays `spans` out in lines `width` wide. `tw` measures text in a font; `bw` gives a box's
// (Field, Check, Swatch) or a Gap's width.
pub(super) fn wrap(spans: &[Span], width: i32, tw: impl FnMut(&str, Font) -> i32, bw: impl Fn(&Span) -> i32) -> Vec<Vec<Piece>> {
    let mut b = Breaker { width, tw, lines: vec![], line: vec![], x: 0, pend: 0, word: vec![], word_w: 0, spaces: vec![] };
    for (i, sp) in spans.iter().enumerate() {
        match sp {
            Span::Text(t, f, _) | Span::Link(t, f, _, _) => b.text(i, t, *f),
            Span::Gap(_) => {
                b.flush();
                b.pend += bw(sp);
            }
            Span::Break => {
                b.flush();
                b.end_line();
            }
            _ => {
                b.flush();
                b.word.push(Frag { span: i, from: 0, to: 0, w: bw(sp), src: None });
                b.word_w = bw(sp);
                b.flush();
            }
        }
    }
    b.flush();
    if !b.line.is_empty() {
        b.end_line();
    }
    b.lines
}

impl<'a, M: FnMut(&str, Font) -> i32> Breaker<'a, M> {
    fn text(&mut self, i: usize, t: &'a str, f: Font) {
        let mut start = 0;
        for (at, c) in t.char_indices() {
            if c != ' ' {
                continue;
            }
            if at > start {
                self.frag(i, t, f, start, at);
            }
            self.flush();
            // Not at a line's start.
            if !self.line.is_empty() {
                self.pend += self.space(f);
            }
            start = at + 1;
        }
        if start < t.len() {
            self.frag(i, t, f, start, t.len());
        }
    }
    fn space(&mut self, f: Font) -> i32 {
        if let Some(&(_, w)) = self.spaces.iter().find(|(k, _)| *k == f) {
            return w;
        }
        let w = (self.tw)(" ", f);
        self.spaces.push((f, w));
        w
    }
    fn frag(&mut self, span: usize, t: &'a str, f: Font, from: usize, to: usize) {
        let w = (self.tw)(&t[from..to], f);
        self.word.push(Frag { span, from, to, w, src: Some((t, f)) });
        self.word_w += w;
    }
    fn end_line(&mut self) {
        self.lines.push(mem::take(&mut self.line));
        self.x = 0;
        self.pend = 0;
    }
    // Places the word gathered so far: on this line if it fits, else on the next; cut if
    // it fits on no line.
    fn flush(&mut self) {
        if self.word.is_empty() {
            return;
        }
        let word = mem::take(&mut self.word);
        let ww = mem::replace(&mut self.word_w, 0);
        if !self.line.is_empty() && self.x + self.pend + ww > self.width {
            self.end_line();
        }
        let fits = self.x + self.pend + ww <= self.width;
        self.x += self.pend;
        self.pend = 0;
        for fr in word {
            if fits { self.place(fr) } else { self.cut(fr) }
        }
    }
    // At x; joined to the line's last piece when it is the same span's text (only spaces
    // between), so it draws in one go.
    fn place(&mut self, fr: Frag) {
        let end = self.x + fr.w;
        match self.line.last_mut() {
            Some(p) if p.span == fr.span && fr.src.is_some() && p.to > p.from => {
                p.to = fr.to;
                p.w = end - p.x;
            }
            _ => self.line.push(Piece { span: fr.span, from: fr.from, to: fr.to, x: self.x, w: fr.w }),
        }
        self.x = end;
    }
    // A piece of a word too wide for any line: as much as fits, the rest on new lines.
    fn cut(&mut self, fr: Frag) {
        let Some((t, f)) = fr.src else {
            if !self.line.is_empty() && self.x + fr.w > self.width {
                self.end_line();
            }
            return self.place(fr);
        };
        let mut from = fr.from;
        loop {
            let w = if from == fr.from { fr.w } else { (self.tw)(&t[from..fr.to], f) };
            if self.x + w <= self.width {
                return self.place(Frag { from, w, ..fr });
            }
            let mut end = self.fit(t, f, from, fr.to, self.width - self.x);
            if end == from {
                if !self.line.is_empty() {
                    self.end_line();
                    continue;
                }
                // Not one character fits an empty line: it goes anyway.
                end = from + t[from..].chars().next().map_or(1, char::len_utf8);
            }
            let w = (self.tw)(&t[from..end], f);
            self.place(Frag { from, to: end, w, ..fr });
            self.end_line();
            from = end;
            if from >= fr.to {
                return;
            }
        }
    }
    // The end of the longest head of t[from..to] at most `room` wide (`from`: none).
    fn fit(&mut self, t: &str, f: Font, from: usize, to: usize, room: i32) -> usize {
        let ends: Vec<usize> = t[from..to].char_indices().map(|(i, _)| from + i).skip(1).chain([to]).collect();
        let (mut lo, mut hi) = (0, ends.len());
        // ends[..lo] fit, ends[hi..] do not.
        while lo < hi {
            let mid = (lo + hi) / 2;
            if (self.tw)(&t[from..ends[mid]], f) <= room { lo = mid + 1 } else { hi = mid }
        }
        if lo == 0 { from } else { ends[lo - 1] }
    }
}

#[cfg(test)]
#[path = "wrap_tests.rs"]
mod tests;
